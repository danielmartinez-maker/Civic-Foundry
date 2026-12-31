//! The shelters of a city, and those who sleep there.

use super::{City, PlaceRefusal};
use crate::shelters::{BedsRefusal, CONSTRUCTION_COST, LABEL, Shelters};

impl City {
    pub fn shelters(&self) -> &Shelters {
        &self.shelters
    }

    /// Builds one at these coordinates and pays for it.
    pub(super) fn do_place_shelter(&mut self, x: f64, y: f64) -> Result<(), PlaceRefusal> {
        let cell = self.free_cell(x, y)?;
        self.treasury
            .try_debit(CONSTRUCTION_COST, format!("Build {LABEL}"))
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.shelters.open(cell);
        Ok(())
    }

    /// Changes how many beds the shelter in a cell has.
    pub(super) fn do_set_shelter_beds(
        &mut self,
        cell: usize,
        beds: u32,
    ) -> Result<(), BedsRefusal> {
        self.shelters.set_beds(cell, beds)
    }

    /// The beds that people can sleep in now. A city that does not pay all its bills has
    /// staff for fewer.
    pub fn open_beds(&self) -> f64 {
        self.shelters.open_beds(self.services.payment_ratio())
    }

    /// How many people without a home have a bed.
    pub fn sheltered(&self) -> f64 {
        f64::min(self.households.homeless(), self.open_beds())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::Cleared;
    use crate::parks::ParkKind;
    use crate::shelters::{monthly_cost, staff};
    use crate::zones::{ZoneKind, Zoning};

    const AT: (f64, f64) = (51.0, 38.0);

    fn again(city: &City) -> City {
        City::load(&save(city)).ok().unwrap()
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn step_to(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    /// Where a shelter fits in the living city.
    fn free_site(city: &City) -> (f64, f64) {
        let width = city.world.terrain().grid.width;
        let mut trial = again(city);
        (0..city.world.terrain().buildable.len())
            .map(|cell| ((cell % width) as f64, (cell / width) as f64))
            .find(|&(x, y)| trial.place_shelter(x, y).is_ok())
            .unwrap_or(AT)
    }

    /// A town with few free homes and a shelter, and the cell of the shelter.
    fn full_town() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        while city.population() < 0.94 * city.outlook().affordability.physical_capacity
            || !(city.tick + 10).is_multiple_of(50)
        {
            city.step().unwrap();
            assert!(city.tick < 5_000, "the town is never full");
        }
        let (x, y) = free_site(&city);
        city.place_shelter(x, y).unwrap();
        let cell = city.shelters().list().next().unwrap().0;
        (city, cell)
    }

    /// Tears down homes until at least so many people have none. The city has the money for
    /// what it owes their owners.
    fn lose_homes(city: &mut City, people: f64) {
        city.treasury.credit(1_000_000.0, "Test".into());
        while city.households().homeless() < people {
            let buildings = city.buildings().on_lots();
            let homes = buildings
                .iter()
                .filter(|(_, it)| it.definition.zone == ZoneKind::Residential);
            let cell = homes.map(|(&cell, _)| cell).min().unwrap();
            city.tear_down(cell).unwrap();
        }
    }

    /// Takes the zones away where nothing stands, so that nobody builds new homes.
    fn stop_building(city: &mut City) {
        let zones = city.zones().cells().iter().enumerate();
        let zoned = zones.filter(|(_, zone)| zone.is_some());
        let zoned = zoned.map(|(cell, _)| cell);
        let standing = city.buildings().on_lots();
        let empty = zoned.filter(|cell| !standing.contains_key(cell));
        for cell in empty.collect::<Vec<_>>() {
            city.tear_down(cell).unwrap();
        }
    }

    /// Goes to when people have moved after the end of the month.
    fn end_month(city: &mut City) {
        let month = city.tick - city.tick % 50 + 50;
        step_to(city, month + 6);
    }

    #[test]
    fn people_with_a_bed_stay_in_the_city() {
        let (mut with, cell) = full_town();
        with.set_shelter_beds(cell, 80).unwrap();
        let mut without = again(&with);
        without.tear_down(cell).unwrap();
        for city in [&mut with, &mut without] {
            lose_homes(city, 5.0);
        }
        let homeless = with.households().homeless();
        assert!(homeless < 80.0);
        assert_eq!(with.sheltered(), homeless);
        assert_eq!(without.sheltered(), 0.0);
        let before = with.population();
        for city in [&mut with, &mut without] {
            end_month(city);
        }
        assert!(with.population() >= before - 1.0, "{before}");
        assert!(without.population() <= before - homeless + 1.0);
        assert!(without.households().homeless() < 1.0);
    }

    #[test]
    fn only_as_many_stay_as_there_are_beds() {
        let (mut city, cell) = full_town();
        lose_homes(&mut city, 30.0);
        assert_eq!(city.shelters().at(cell), Some(20));
        assert_eq!(city.sheltered(), 20.0);
        let largest = city
            .households
            .all()
            .iter()
            .filter(|it| it.home().is_none());
        let largest = largest.map(|it| it.size()).fold(0.0, f64::max);
        end_month(&mut city);
        // Households stay together, so some beds are left if the next one does not fit.
        let homeless = city.households().homeless();
        assert!(homeless <= 20.0 && homeless + largest > 20.0, "{homeless}");
        // They leave when the shelter goes away.
        city.tear_down(cell).unwrap();
        end_month(&mut city);
        assert!(city.households().homeless() < 1.0);
    }

    /// How many more people the homes have room for. Someone who leaves at the end of a
    /// month leaves a place until the next.
    fn free_homes(city: &City) -> f64 {
        let housed = city.population() - city.households().homeless();
        city.outlook().affordability.physical_capacity - housed
    }

    #[test]
    fn they_move_into_the_next_free_home_and_nobody_new_comes_before() {
        let (mut city, cell) = full_town();
        city.set_shelter_beds(cell, 80).unwrap();
        lose_homes(&mut city, 20.0);
        stop_building(&mut city);
        // Some find the last free homes.
        end_month(&mut city);
        let homeless = city.households().homeless();
        for _ in 0..4 {
            let born = |city: &City| city.households().summary().life_cycle.births;
            let before = city.population() - born(&city);
            end_month(&mut city);
            assert!(
                city.population() - born(&city) <= before + 0.5,
                "newcomers without a home"
            );
        }
        // People die or leave because of stress, and those in the shelter get their homes.
        assert!(free_homes(&city) < 1.5, "{}", free_homes(&city));
        assert!(city.households().homeless() <= homeless);

        // Someone leaves a home that is full.
        let homeless = city.households().homeless();
        let everyone = city.population();
        let mut full: Vec<_> = city.households().housed().iter().collect();
        full.sort_by(|a, b| b.1.total_cmp(a.1));
        let (home, _) = full[0];
        let here = city.households().at_home().filter(|(it, _)| it == home);
        let here: Vec<_> = here.map(|(_, it)| it.number).collect();
        let gone = city.households.send_away(4.0, here.into_iter());
        end_month(&mut city);
        let left = city.households().homeless();
        assert!(left <= homeless - 3.0, "{homeless} {left}");
        assert!(free_homes(&city) < 1.5, "{}", free_homes(&city));
        assert!(city.population() <= everyone - gone + 1.0);
    }

    #[test]
    fn a_city_that_does_not_pay_its_bills_has_fewer_beds() {
        let mut shelters = Shelters::default();
        assert_eq!(shelters.open_beds(1.0), 0.0);
        shelters.open(5);
        shelters.open(7);
        shelters.set_beds(7, 80).unwrap();
        assert_eq!(shelters.open_beds(1.0), 100.0);
        assert_eq!(shelters.open_beds(0.505), 50.0);
        assert_eq!(shelters.open_beds(0.0), 0.0);
        assert_eq!(shelters.open_beds(f64::NAN), 0.0);
    }

    #[test]
    fn shelters_cost_money_and_employ_residents() {
        let mut with = City::living().ok().unwrap();
        let mut without = again(&with);
        let (x, y) = free_site(&with);
        let cash = with.treasury.balance();
        with.place_shelter(x, y).unwrap();
        assert_eq!(with.treasury.balance(), cash - CONSTRUCTION_COST);
        let cell = with.shelters().list().next().unwrap().0;
        with.set_shelter_beds(cell, 80).unwrap();
        for city in [&mut with, &mut without] {
            step_to(city, 150);
        }
        let bill = |city: &City| city.last_settlement().facility_operating_cost;
        assert!((bill(&with) - bill(&without) - 450.0).abs() < 1.0);
        let employed = |city: &City| city.economy().employment().employed;
        assert!(employed(&with) > employed(&without));
        for [less, more] in [[20, 40], [40, 80]] {
            assert!(monthly_cost(less) < monthly_cost(more) && staff(less) < staff(more));
        }
    }

    #[test]
    fn people_with_a_bed_do_not_vote_against_the_mayor() {
        let (mut with, cell) = full_town();
        lose_homes(&mut with, 5.0);
        let sheltered = with.public_opinion();
        with.shelters.close(cell).unwrap();
        let [with, without] = [sheltered, with.public_opinion()];
        assert_eq!(with.homeless_adults, without.homeless_adults);
        let [with, without] = [with, without].map(|it| it.city.unwrap());
        assert!(with.votes_against < without.votes_against);
        assert_eq!(with.votes_for, without.votes_for);
        assert_eq!(with.approval, without.approval);
    }

    #[test]
    fn what_is_refused_changes_nothing() {
        let (mut city, cell) = full_town();
        let before = save(&city);
        assert_eq!(city.set_shelter_beds(cell, 30), Err(BedsRefusal::Number));
        assert_eq!(city.set_shelter_beds(0, 20), Err(BedsRefusal::NoShelter));
        let width = city.world.terrain().grid.width;
        let (x, y) = ((cell % width) as f64, (cell / width) as f64);
        assert_eq!(city.place_shelter(x, y), Err(PlaceRefusal::Occupied));
        assert_eq!(city.place_shelter(-1.0, y), Err(PlaceRefusal::Unbuildable));
        assert!(before == save(&city));
        assert!(!city.can_be_zoned(cell, Zoning::Residential));
        assert!(city.place_park(ParkKind::PocketPark, x, y).is_err());
        assert!(city.place_library(x, y).is_err());

        assert_eq!(city.tear_down(cell), Ok(Cleared::Shelter));
        assert!(city.can_be_zoned(cell, Zoning::Residential));
        assert!(city.saved().city.shelters.is_none());
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash - 10.0, "Test".into()).unwrap();
        let before = save(&city);
        let result = city.place_shelter(x, y);
        assert_eq!(result, Err(PlaceRefusal::InsufficientFunds));
        assert!(before == save(&city));
    }

    #[test]
    fn a_loaded_city_with_people_in_a_shelter_goes_on_in_the_same_way() {
        let (mut city, _) = full_town();
        lose_homes(&mut city, 5.0);
        end_month(&mut city);
        assert!(city.sheltered() > 0.0);
        let text = save(&city);
        let mut loaded = City::load(&text).ok().unwrap();
        assert!(text == save(&loaded));
        for city in [&mut city, &mut loaded] {
            let later = city.tick + 220;
            step_to(city, later);
        }
        assert!(save(&city) == save(&loaded));
    }

    #[test]
    fn saves_with_impossible_shelters_are_refused() {
        let (mut city, cell) = full_town();
        let width = city.world.terrain().grid.width;
        let (x, y) = (cell % width, cell / width);
        let library = free_site(&city);
        city.place_library(library.0, library.1).unwrap();
        let good = serde_json::to_value(city.saved()).unwrap();
        let load = |shelters: serde_json::Value| {
            let mut save = good.clone();
            save["shelters"] = shelters;
            City::load(&serde_json::to_vec(&save).unwrap())
        };
        let here = serde_json::json!({ "x": x, "y": y, "beds": 40 });
        assert!(load(serde_json::json!([here])).is_ok());
        for shelters in [
            serde_json::json!([here, here]),
            serde_json::json!([{ "x": x, "y": y, "beds": 30 }]),
            serde_json::json!([{ "x": x, "y": y, "beds": -20 }]),
            serde_json::json!([{ "x": library.0, "y": library.1, "beds": 20 }]),
            serde_json::json!([{ "x": 1e4, "y": y, "beds": 20 }]),
            serde_json::json!({}),
        ] {
            assert!(load(shelters.clone()).is_err(), "{shelters}");
        }
    }
}
