//! Builds homes for the city, and counts who lives there.

use super::City;
use crate::building_types::Definition;
use crate::buildings::LotBuilding;
use crate::public_homes::{CONSTRUCTION, HomesRefusal, Plan, PublicHomes, PublicRent, upkeep};
use crate::zones::{ZoneKind, Zoning};
use prism_domain::buildings::{LotBuildingStatus, ProjectTerms};

impl City {
    pub fn public_homes(&self) -> &PublicHomes {
        &self.public_homes
    }

    /// The buildings that the city could put on the lot in a cell, the smallest first.
    pub fn public_home_plans(&self, cell: usize) -> Result<Vec<Plan>, HomesRefusal> {
        let mut parcels = self.plots.at(cell).iter();
        let lots = parcels.find_map(|&position| {
            let parcel = &self.parcels.list_parcels()[position];
            let zone = Zoning::of_parcels(&parcel.zoning_district_id).map(Zoning::kind);
            let lots = self.plots.lots_of(position);
            let first = lots.first()?;
            let is_for_homes = zone == Some(ZoneKind::Residential) && zone == Some(first.zone);
            is_for_homes.then_some(lots)
        });
        let lots = lots.ok_or(HomesRefusal::NoLot)?;
        if lots.iter().any(|lot| self.is_taken(lot.cell)) {
            return Err(HomesRefusal::Taken);
        }
        let lot = &lots[0];
        if !self.world.suitability(lot.cell).rejections.is_empty() {
            return Err(HomesRefusal::NotAllowed);
        }
        let access = self.person_accessibility();
        let plot = self.plot(lot, &self.land_prices(access), access, &self.leisure());
        let kinds = self
            .definitions
            .buildings()
            .iter()
            .filter(|kind| kind.zone == lot.zone);
        let projects = kinds.map(|kind| plot.on_lot(kind));
        let plans = projects
            .filter(|project| project.legal)
            .map(|project| Plan {
                cell: lot.cell,
                definition: project.definition,
                // The city does not pay itself a fee.
                cost: (project.land_value
                    + project.hard_construction_cost
                    + project.soft_costs
                    + project.site_preparation_cost)
                    .ceil(),
            });
        Ok(plans.collect())
    }

    /// Lets the city build homes on the lot in a cell, and pays for them.
    pub(super) fn do_build_public_homes(
        &mut self,
        cell: usize,
        kind: &str,
    ) -> Result<Plan, HomesRefusal> {
        let plans = self.public_home_plans(cell)?.into_iter();
        let mut plans = plans.filter(|plan| plan.definition.id == kind);
        let plan = plans.next().ok_or(HomesRefusal::NotAllowed)?;
        self.treasury
            .try_debit(plan.cost, CONSTRUCTION.into())
            .map_err(|_| HomesRefusal::InsufficientFunds)?;
        self.buildings.put(
            plan.cell,
            LotBuilding {
                definition: plan.definition,
                status: LotBuildingStatus::Construction,
                construction_started_tick: self.tick,
                completion_tick: self.tick + u64::from(plan.definition.construction_ticks),
                terms: ProjectTerms::default(),
            },
        );
        self.public_homes.add(plan.cell);
        self.units = None;
        self.settle_buildings();
        Ok(plan)
    }

    /// Changes what tenants of the city pay, from when homes get new prices.
    pub(super) fn do_set_public_rent(&mut self, rent: PublicRent) {
        self.public_homes.ask(rent);
    }

    /// The finished buildings of the city.
    fn open_public_homes(&self) -> impl Iterator<Item = (usize, &'static Definition)> {
        let cells = self.public_homes.list();
        cells.filter_map(|cell| {
            let building = self.buildings.on_lots().get(&cell)?;
            (building.status == LotBuildingStatus::Occupied).then_some((cell, building.definition))
        })
    }

    /// How many people live in homes of the city.
    pub fn public_tenants(&self) -> f64 {
        let housed = self.households.housed().iter();
        let there = housed.filter(|(home, _)| self.public_homes.is_at(home.address.cell));
        there.fold(0.0, |sum, (_, count)| sum + count)
    }

    /// For how many more people the city has homes.
    pub(super) fn empty_public_room(&self) -> f64 {
        let room = self.open_public_homes();
        let room = room.fold(0.0, |sum, (_, it)| sum + f64::from(it.resident_capacity));
        f64::max(0.0, room - self.public_tenants())
    }

    /// What the households in the building in a cell, or in all of the city's, pay each month.
    pub fn public_rents(&self, at: Option<usize>) -> f64 {
        let groups = self.households.groups().filter(|it| {
            let cell = it.home.address.cell;
            self.public_homes.is_at(cell) && at.is_none_or(|at| at == cell)
        });
        groups.fold(0.0, |sum, it| {
            let home = it.home;
            let offer = self.market.offer(home.address, home.tenure);
            sum + offer.map_or(0.0, |offer| it.households * offer.cost_for(home.band))
        })
    }

    /// What the finished homes of the city cost each month.
    pub fn public_homes_upkeep(&self) -> f64 {
        let kinds = self.open_public_homes();
        kinds.fold(0.0, |sum, (_, definition)| sum + upkeep(definition))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::Cleared;
    use crate::homes::{Band, Tenure};
    use crate::people::Household;
    use crate::public_homes::RENT;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn again(city: &City) -> City {
        City::load(&save(city)).ok().unwrap()
    }

    fn months(city: &mut City, count: usize) {
        for _ in 0..50 * count {
            city.step().unwrap();
        }
    }

    /// A town with few free homes, in which one building of homes was torn down, and
    /// its lot. Those who lived there have beds in a shelter.
    fn town() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        while city.population() < 0.94 * city.outlook().affordability.physical_capacity
            || !(city.tick + 10).is_multiple_of(50)
        {
            city.step().unwrap();
            assert!(city.tick < 5_000, "the town is never full");
        }
        let width = city.world.terrain().grid.width;
        let cells = 0..city.world.terrain().buildable.len();
        let mut cells = cells.map(|cell| ((cell % width) as f64, (cell / width) as f64));
        assert!(cells.any(|(x, y)| city.place_shelter(x, y).is_ok()));
        let shelter = city.shelters().list().next().unwrap().0;
        city.set_shelter_beds(shelter, 80).unwrap();
        loop {
            // In some months, too many of them find another home, or they earn too much for
            // homes of the city.
            let homes = city.buildings().on_lots().iter();
            let homes = homes.filter(|(_, it)| it.definition.zone == ZoneKind::Residential);
            for &lot in homes.map(|(lot, _)| lot) {
                let mut without = city.clone();
                without.tear_down(lot).unwrap();
                let is_poor = |it: &Household| it.home().is_some() || it.band == Band::Lower;
                let are_poor = without.households().enumerate().all(|it| is_poor(it.1));
                if are_poor && without.households().homeless() > 5.0 {
                    return (without, lot);
                }
            }
            months(&mut city, 1);
            assert!(city.tick < 5_000, "all find another home");
        }
    }

    /// The same with a small building of the city that opened months ago.
    fn town_with_homes() -> (City, usize) {
        let (mut city, lot) = town();
        let plan = city.public_home_plans(lot).unwrap()[0];
        let plan = city.build_public_homes(lot, plan.definition.id).unwrap();
        months(&mut city, 4);
        (city, plan.cell)
    }

    /// Everybody in homes of the city.
    fn tenants(city: &City) -> Vec<(Band, Tenure, f64)> {
        let housed = city.households().housed().iter();
        let there = housed.filter(|(home, _)| city.public_homes().is_at(home.address.cell));
        there
            .map(|(home, &count)| (home.band, home.tenure, count))
            .collect()
    }

    #[test]
    fn the_city_pays_for_a_building_that_opens_when_it_is_finished() {
        let (mut city, lot) = town();
        let plans = city.public_home_plans(lot).unwrap();
        assert!(plans.is_sorted_by(|a, b| a.cost < b.cost));
        let plan = plans[0];
        assert!(plan.cost > plan.definition.base_construction_cost);
        let cash = city.treasury.balance();
        assert_eq!(city.build_public_homes(lot, plan.definition.id), Ok(plan));
        assert_eq!(city.treasury.balance(), cash - plan.cost);
        let status = |city: &City| city.buildings().on_lots()[&plan.cell].status;
        assert_eq!(status(&city), LotBuildingStatus::Construction);
        assert!(city.public_homes().is_at(plan.cell));
        assert_eq!(city.public_homes_upkeep(), 0.0, "it is not finished");
        months(&mut city, 1);
        assert_eq!(status(&city), LotBuildingStatus::Occupied);
        assert_eq!(city.public_homes_upkeep(), upkeep(plan.definition));
    }

    #[test]
    fn only_people_with_low_incomes_live_there_and_pay_what_they_can_afford() {
        let (mut city, cell) = town_with_homes();
        let address = city.address(cell);
        for _ in 0..12 {
            let tenants = tenants(&city);
            assert!(!tenants.is_empty());
            for (band, tenure, _) in &tenants {
                assert_eq!((*band, *tenure), (Band::Lower, Tenure::Renter));
            }
            let count: f64 = tenants.iter().map(|it| it.2).sum();
            assert!((count - city.public_tenants()).abs() < 1e-9);
            months(&mut city, 1);
        }
        let rental = city.market().offer(address, Tenure::Renter).unwrap();
        assert_eq!(rental.cost_for(Band::Lower), RENT);
        assert!(!rental.burdens(Band::Lower));
        let kind = city.buildings().on_lots()[&cell].definition;
        assert_eq!(rental.capacity, f64::from(kind.resident_capacity));
        let owned = city.market().offer(address, Tenure::Owner).unwrap();
        assert_eq!(owned.capacity, 0.0);
    }

    #[test]
    fn a_lower_rent_counts_from_the_next_month_and_after_loading() {
        let (mut city, cell) = town_with_homes();
        let usual = serde_json::to_value(city.saved()).unwrap();
        assert!(usual["publicHomes"].get("rent").is_none());
        let pays = |city: &City| {
            let rental = city.market().offer(city.address(cell), Tenure::Renter);
            rental.unwrap().cost_for(Band::Lower)
        };
        let others = |city: &City| {
            let offers = city.market().offers().iter();
            let others = offers.filter(|it| it.address.cell != cell);
            others.map(|it| it.monthly_cost).collect::<Vec<_>>()
        };
        assert_eq!(pays(&city), RENT);
        let mut usual = city.clone();
        city.set_public_rent(PublicRent::Half);
        assert_eq!(pays(&again(&city)), RENT, "tenants have a contract");
        months(&mut city, 1);
        months(&mut usual, 1);
        assert_eq!((pays(&city), pays(&usual)), (250.0, RENT));
        assert_eq!(others(&city), others(&usual));
        let (less, more) = (city.public_rents(None), usual.public_rents(None));
        assert!(less > 0.0 && less < more, "{less}, {more}");
        // Rents change only when homes get new prices, also if it is loaded before that.
        city.set_public_rent(PublicRent::Reduced);
        let mut loaded = again(&city);
        assert_eq!(pays(&loaded), 250.0);
        months(&mut city, 2);
        months(&mut loaded, 2);
        assert_eq!(pays(&city), 375.0);
        assert_eq!(save(&loaded), save(&city));
    }

    #[test]
    fn no_save_has_a_rent_of_the_city_for_homes_of_others() {
        let (mut city, _) = town_with_homes();
        city.set_public_rent(PublicRent::Half);
        months(&mut city, 1);
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        let homes = saved["homePrices"]["buildings"].as_array_mut().unwrap();
        let with = |it: &serde_json::Value| it.get("publicRent").is_some();
        assert_eq!(homes.iter().filter(|it| with(it)).count(), 1);
        let other = homes.iter_mut().find(|it| !with(it)).unwrap();
        other["publicRent"] = serde_json::json!(250);
        assert!(City::load(saved.to_string().as_bytes()).is_err());
    }

    #[test]
    fn people_without_a_home_get_one_before_others_come() {
        let (mut city, lot) = town();
        let homeless = city.households().homeless();
        assert!(homeless > 5.0);
        let before = city.population();
        let deaths = |city: &City| city.households().summary().life_cycle.deaths;
        let died = deaths(&city);
        let plan = city.public_home_plans(lot).unwrap()[0];
        city.build_public_homes(lot, plan.definition.id).unwrap();
        for month in 0.. {
            let waiting = city.households().homeless();
            if waiting < homeless / 2.0 {
                break;
            }
            assert!(month < 8, "{waiting} of {homeless} still wait");
            let next = city.households().next_household;
            months(&mut city, 1);
            // Others only get homes that are too small for those who wait.
            let all = || city.households().enumerate().map(|(_, it)| it);
            let waiting = all().filter(|it| it.home().is_none());
            let smallest = waiting.map(|it| it.members.len()).min();
            let new = all().filter(|it| it.number >= next && it.home().is_some());
            let largest = new.map(|it| it.members.len()).max();
            let came_first = smallest.is_some_and(|size| largest >= Some(size));
            assert!(!came_first, "others came first");
        }
        // They got homes, and did not just leave.
        let died = deaths(&city) - died;
        assert!(city.population() >= before - died - 1.0);
    }

    #[test]
    fn empty_homes_of_the_city_bring_nobody_to_it() {
        let (mut city, _) = town();
        let shelter = city.shelters().list().next().unwrap().0;
        city.tear_down(shelter).unwrap();
        // Those who wait for a home leave.
        let all = city.households().enumerate().map(|(_, it)| it);
        let waiting: Vec<_> = all
            .filter(|it| it.home().is_none())
            .map(|it| it.number)
            .collect();
        let people = city.households().homeless();
        city.households.send_away(people, waiting.into_iter());
        months(&mut city, 1);
        assert_eq!(city.households().homeless(), 0.0);
        let lots: Vec<_> = city.lots().iter().map(|it| it.cell).collect();
        let lot = lots
            .into_iter()
            .find(|&it| city.public_home_plans(it).is_ok());
        let lot = lot.expect("the lot is still free");
        let plan = city.public_home_plans(lot).unwrap()[0];
        city.build_public_homes(lot, plan.definition.id).unwrap();
        for _ in 0..12 {
            months(&mut city, 1);
            let public: Vec<_> = city.public_homes().list().collect();
            let homes = city.buildings().on_lots().iter();
            let homes = homes.filter(|(cell, it)| {
                it.status == LotBuildingStatus::Occupied && !public.contains(cell)
            });
            let private: u32 = homes.map(|it| it.1.definition.resident_capacity).sum();
            let private = f64::from(private);
            assert!(city.population() <= private + city.public_tenants() + 1.0);
        }
    }

    #[test]
    fn the_rents_come_in_and_the_upkeep_is_paid() {
        let (mut city, cell) = town_with_homes();
        let kind = city.buildings().on_lots()[&cell].definition;
        // The rents of the last month are on their way.
        let expected = city.public_homes().saved(1).unwrap().collected;
        // Nobody lives in more than one home.
        let most = RENT * f64::from(kind.resident_capacity);
        assert!(expected > 0.0 && expected <= most, "{expected} {most}");
        let services = city.services().total_operating_cost()
            + city.shelters().operating_cost()
            + upkeep(kind);
        months(&mut city, 1);
        let settlement = *city.last_settlement();
        assert_eq!(settlement.public_rent_revenue, expected);
        assert_ne!(
            crate::budget::operating_credit(&settlement).grade,
            crate::budget::Grade::Invalid
        );
        assert!((settlement.service_operating_cost - services).abs() < 1.0);
        let homes = city.buildings().on_lots().iter();
        let homes = homes.filter(|(at, _)| !city.public_homes().is_at(**at));
        let homes = homes.map(|(_, it)| (it.definition, 1.0));
        assert_eq!(settlement.tax_revenue, city.taxes().revenue(homes).total);
        let all = settlement.tax_revenue
            + settlement.public_rent_revenue
            + settlement.transit_fare_revenue;
        let net = settlement.net_recurring_balance + settlement.facility_operating_cost;
        assert!((net - all).abs() < 1e-6, "{settlement:?}");
        assert_eq!(city.public_rents(None), city.public_rents(Some(cell)));
        assert_eq!(city.public_rents(Some(cell + 1)), 0.0);
    }

    #[test]
    fn nobody_sells_or_replaces_homes_of_the_city() {
        let (mut city, cell) = town_with_homes();
        let kind = city.buildings().on_lots()[&cell].definition;
        months(&mut city, 60);
        assert_eq!(city.buildings().on_lots()[&cell].definition, kind);
        let mut units = city.units().into_iter();
        let units = units.find(|it| it.address.cell == cell).unwrap();
        assert_eq!((units.owner_occupied, units.listed_for_sale), (0, 0));
        let parcel = city.parcel_at(cell).unwrap().id.clone();
        assert_eq!(city.property().land.owner_of(&parcel), None);
        let owners: Vec<_> = city.property().land.owners().collect();
        assert!(!owners.is_empty(), "nobody owns anything");
    }

    #[test]
    fn what_is_refused_changes_nothing() {
        let (mut city, lot) = town();
        let id = city.public_home_plans(lot).unwrap()[0].definition.id;
        let on_lots = city.buildings().on_lots();
        let is_home = |it: &LotBuilding| it.definition.zone == ZoneKind::Residential;
        let taken = *on_lots.iter().find(|(_, it)| is_home(it)).unwrap().0;
        let shop = on_lots.iter().find(|(_, it)| !is_home(it));
        let shop = *shop.unwrap().0;
        let road = city.roads().cells().iter().position(Option::is_some);
        let before = save(&city);
        for (cell, kind, why) in [
            (taken, id, HomesRefusal::Taken),
            (shop, id, HomesRefusal::NoLot),
            (road.unwrap(), id, HomesRefusal::NoLot),
            (lot, "commercial_shop", HomesRefusal::NotAllowed),
            (lot, "castle", HomesRefusal::NotAllowed),
        ] {
            assert_eq!(city.build_public_homes(cell, kind), Err(why), "{kind}");
        }
        assert!(before == save(&city));
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash - 10.0, "Test".into()).unwrap();
        let before = save(&city);
        let result = city.build_public_homes(lot, id);
        assert_eq!(result, Err(HomesRefusal::InsufficientFunds));
        assert!(before == save(&city));
    }

    #[test]
    fn homes_of_the_city_can_be_torn_down() {
        let (mut city, cell) = town_with_homes();
        let living = city.public_tenants();
        assert!(living > 0.0);
        assert_eq!(
            city.tear_down(cell),
            Ok(Cleared::Building(ZoneKind::Residential))
        );
        assert!(!city.public_homes().is_at(cell));
        assert_eq!(city.public_tenants(), 0.0);
        // The last rents still come in.
        months(&mut city, 2);
        assert!(city.saved().city.public_homes.is_none());
        assert!(city.public_home_plans(cell).is_ok());
    }

    #[test]
    fn a_loaded_city_with_its_own_homes_goes_on_in_the_same_way() {
        let (mut city, _) = town_with_homes();
        for _ in 0..13 {
            city.step().unwrap();
        }
        let mut loaded = again(&city);
        assert!(save(&city) == save(&loaded));
        for city in [&mut city, &mut loaded] {
            months(city, 13);
        }
        assert!(save(&city) == save(&loaded));
    }

    #[test]
    fn saves_with_impossible_homes_are_refused() {
        let (city, cell) = town_with_homes();
        let good = serde_json::to_value(city.saved()).unwrap();
        let load = |homes: serde_json::Value| {
            let mut save = good.clone();
            save["publicHomes"] = homes;
            City::load(&serde_json::to_vec(&save).unwrap())
        };
        let width = city.world.terrain().grid.width;
        let place = |cell: usize| serde_json::json!({ "x": cell % width, "y": cell / width });
        let here = place(cell);
        let homes = |buildings: serde_json::Value, collected: f64| serde_json::json!({ "buildings": buildings, "collected": collected });
        assert!(load(homes(serde_json::json!([here]), 100.0)).is_ok());
        let on_lots = city.buildings().on_lots().iter();
        let mut shops = on_lots.filter(|it| it.1.definition.zone != ZoneKind::Residential);
        let shop = place(*shops.next().unwrap().0);
        // Someone owns a home there, or has a high income.
        let housed = city.households().housed().keys();
        let mut others = housed.filter(|it| it.band != Band::Lower);
        let private = place(others.next().unwrap().address.cell);
        for wrong in [
            homes(serde_json::json!([here, here]), 0.0),
            homes(serde_json::json!([here, shop]), 0.0),
            homes(serde_json::json!([here, private]), 0.0),
            homes(serde_json::json!([{ "x": 1e4, "y": 2 }]), 0.0),
            homes(serde_json::json!([here]), -1.0),
            serde_json::json!([]),
        ] {
            assert!(load(wrong.clone()).is_err(), "{wrong}");
        }
    }
}
