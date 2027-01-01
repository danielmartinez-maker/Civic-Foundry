//! What a limit on rents does to homes, renters and owners.

use std::collections::BTreeMap;

use super::City;
use crate::homes::{Address, Tenure};
use crate::households::Group;

use crate::rent_limit::{Covenant, CovenantQuote, CovenantRefusal, RentLimit, Rise, valid_gross};
use prism_domain::js_math::{MAX_SAFE_INTEGER, round};

/// What renters pay less than the market asks for, in a month.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeldRents {
    /// Those who pay less.
    pub households: f64,
    pub amount: f64,
}

impl City {
    pub fn rent_limit(&self) -> &RentLimit {
        &self.rent_limit
    }

    /// Existing active municipal covenant, only for the actual building it names.
    pub fn rent_covenant_at(&self, cell: usize) -> Option<Covenant> {
        let identity = self.buildings.id_at(cell)?;
        self.rent_limit.covenant(identity, self.tick)
    }

    /// The displayed gross offer, independent of any tenant aid, is the base for
    /// the ceiling. A covenant is available only for an existing private rental.
    pub fn rent_covenant_quote(&self, cell: usize) -> Result<CovenantQuote, CovenantRefusal> {
        use CovenantRefusal::*;
        let identity = self.buildings.id_at(cell).ok_or(NotPrivateRental)?;
        if self.rent_limit.covenant(identity, self.tick).is_some() {
            return Err(AlreadyActive);
        }
        let private_rental = !self.public_homes.is_at(cell)
            && self.buildings.in_use(cell)
            && self
                .households
                .living_at(cell)
                .any(|(home, _)| home.tenure == Tenure::Renter);
        if !private_rental {
            return Err(NotPrivateRental);
        }
        let address = Address::new(cell, self.world.terrain().grid.width);
        let offer = self
            .market
            .offer(address, Tenure::Renter)
            .ok_or(NotPrivateRental)?;
        let amount = round(offer.monthly_cost * 100.0);
        if !amount.is_finite() || amount > MAX_SAFE_INTEGER || !valid_gross(amount as i64) {
            return Err(NotPrivateRental);
        }
        let first_bill = (self.tick / super::tick::TICKS_PER_MONTH)
            .checked_add(1)
            .and_then(|month| month.checked_mul(super::tick::TICKS_PER_MONTH))
            .filter(|&bill| bill <= MAX_SAFE_INTEGER as u64)
            .ok_or(CalendarEnded)?;
        Ok(CovenantQuote {
            identity: identity.packed(),
            gross_cents: amount as i64,
            first_bill,
        })
    }

    /// Applies a real building-specific cap through the existing price owner,
    /// after rechecking all observed terms. This is a city policy, not a
    /// contract made on behalf of the owner, and it never creates money.
    pub(super) fn do_apply_rent_covenant(
        &mut self,
        cell: usize,
        identity: u64,
        gross_cents: i64,
        first_bill: u64,
        months: u8,
    ) -> Result<(), CovenantRefusal> {
        let quote = self.rent_covenant_quote(cell)?;
        if (quote.identity, quote.gross_cents, quote.first_bill)
            != (identity, gross_cents, first_bill)
        {
            return Err(CovenantRefusal::TermsChanged);
        }
        let terms = Covenant::new(gross_cents, months, self.tick)?;
        let id = self
            .buildings
            .id_at(cell)
            .ok_or(CovenantRefusal::NotPrivateRental)?;
        // Applying a covenant is not a new appraisal. Only the chosen building's
        // cached gross rent ceiling changes. Rebuilding asking prices from
        // transient land outlook here would make journal replay/load disagree.
        let grid = self.world.terrain().grid;
        let home_at = |at| {
            self.buildings
                .on_lots()
                .get(&at)
                .map(|building| building.definition)
                .filter(|definition| definition.has_homes())
        };
        let mut prices = self.market.saved(grid.width, |at| home_at(at).is_some());
        let quoted = prices
            .buildings
            .iter_mut()
            .find(|price| grid.cell_at(price.x, price.y) == Some(cell))
            .ok_or(CovenantRefusal::TermsChanged)?;
        let cap = terms.cap_cents() as f64 / 100.0;
        quoted.most_rent = Some(quoted.most_rent.map_or(cap, |old| old.min(cap)));
        let market =
            crate::homes::Market::load(&prices, grid, home_at, |at| self.public_homes.is_at(at))
                .map_err(|_| CovenantRefusal::TermsChanged)?;
        // Everything is validated before changing either policy or price state.
        self.rent_limit.start_covenant(id, terms);
        self.recall_prices(market);
        Ok(())
    }

    /// Changes how much rents may rise, between two ticks. It counts from the rents that
    /// people pay now.
    pub(super) fn do_limit_rents(&mut self, rise: Option<Rise>) {
        self.reprice_homes();
        self.rent_limit.choose(rise);
        self.follow_rents();
        self.reprice_homes();
    }

    /// Lets the limit know what homes of private owners cost.
    pub(super) fn follow_rents(&mut self) {
        let rentals = self.market.buildings().map(|(rental, ..)| rental);
        let private = rentals.filter(|it| !self.public_homes.is_at(it.address.cell));
        let rents: BTreeMap<_, _> = private.map(|it| (it.address, it.monthly_cost)).collect();
        self.rent_limit.follow(&rents, self.tick);
    }

    /// What the limit saves for renters in the whole city, or in the building in a cell.
    pub fn held_rents(&self, cell: Option<usize>) -> HeldRents {
        let mut held = HeldRents::default();
        for Group {
            home, households, ..
        } in self.households.groups()
        {
            if home.tenure != Tenure::Renter || cell.is_some_and(|it| it != home.address.cell) {
                continue;
            }
            let offer = self.market.offer(home.address, home.tenure);
            let less = offer.map_or(0.0, |it| it.held_back);
            if less > 0.0 {
                held.households += households;
                held.amount += households * less;
            }
        }
        held
    }

    /// By how much less owners can repair in each building, as if so many people did not
    /// pay for it.
    pub(super) fn held_upkeep(&self) -> BTreeMap<usize, f64> {
        let mut people = BTreeMap::new();
        for (home, amount) in self.households.housed() {
            if home.tenure != Tenure::Renter {
                continue;
            }
            let offer = self.market.offer(home.address, home.tenure);
            let Some(offer) = offer.filter(|it| it.held_back > 0.0) else {
                continue;
            };
            let share = offer.held_back / (offer.monthly_cost + offer.held_back);
            *people.entry(home.address.cell).or_default() += amount * share;
        }
        people
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes::Address;
    use crate::zones::ZoneKind;

    fn town() -> City {
        City::living().ok().unwrap()
    }

    fn pass(city: &mut City, months: u64) {
        let end = (city.tick / 50 + months) * 50;
        while city.tick < end {
            city.step().unwrap();
        }
    }

    fn again(city: &City) -> City {
        let save = serde_json::to_vec(&city.saved()).unwrap();
        City::load(&save).ok().unwrap()
    }

    fn rents(city: &City) -> BTreeMap<Address, f64> {
        let rentals = city.market().buildings().map(|(rental, ..)| rental);
        rentals.map(|it| (it.address, it.monthly_cost)).collect()
    }

    #[test]
    fn rents_stay_as_they_are_while_those_of_others_rise() {
        let mut free = town();
        pass(&mut free, 1);
        let mut limited = again(&free);
        limited.limit_rents(Some(Rise::None));
        let first = rents(&limited);
        let [mut poor, mut poor_limited] = [0.0; 2];
        for _ in 0..18 {
            pass(&mut free, 1);
            pass(&mut limited, 1);
            poor += free.wealth().all.share();
            poor_limited += limited.wealth().all.share();
        }
        let market = rents(&free);
        let now = rents(&limited);
        let mut risen = 0;
        for (address, rent) in &first {
            let Some(now) = now.get(address) else {
                continue;
            };
            assert!(*now <= rent + 0.01, "{now} {rent}");
            risen += usize::from(market.get(address).is_some_and(|it| *it > rent + 50.0));
        }
        assert!(risen > 5, "rents do not rise: {risen}");
        let held = limited.held_rents(None);
        assert!(held.households > 5.0 && held.amount / held.households > 20.0);
        assert_eq!(free.held_rents(None), HeldRents::default());
        // Fewer are poor with rents that stay, if not in each month.
        assert!(poor_limited < poor, "{poor_limited} {poor}");
    }

    #[test]
    fn rents_go_up_at_once_when_the_limit_ends() {
        let mut city = town();
        pass(&mut city, 1);
        city.limit_rents(Some(Rise::None));
        pass(&mut city, 12);
        let before = rents(&city);
        let held = city.held_rents(None).amount;
        assert!(held > 0.0);
        city.limit_rents(None);
        assert_eq!(city.held_rents(None).amount, 0.0);
        let after = rents(&city);
        assert!(before.iter().any(|(at, rent)| after[at] > rent + 20.0));
        assert!(before.iter().all(|(at, rent)| after[at] >= *rent));
        assert!(city.saved().city.rent_limit.is_none());
    }

    #[test]
    fn a_new_rule_starts_from_what_people_pay() {
        let mut city = town();
        pass(&mut city, 1);
        city.limit_rents(Some(Rise::None));
        pass(&mut city, 12);
        // Owners found out this month what they could ask for.
        city.reprice_homes();
        let before = rents(&city);
        city.limit_rents(Some(Rise::FivePercent));
        for (address, rent) in rents(&city) {
            assert!((rent - before[&address]).abs() < 0.01, "{rent}");
        }
    }

    #[test]
    fn owners_who_earn_less_repair_less() {
        let mut free = town();
        pass(&mut free, 1);
        let mut limited = again(&free);
        limited.limit_rents(Some(Rise::None));
        pass(&mut limited, 18);
        let mut other = again(&limited);
        other.rent_limit.choose(None);
        other.reprice_homes();
        assert!(!limited.held_upkeep().is_empty() && other.held_upkeep().is_empty());
        let condition = |city: &City| {
            let standing = city.buildings().standing().iter();
            standing.fold(0.0, |sum, it| sum + it.lifecycle.systems_condition)
        };
        let tick = limited.tick;
        limited.age_buildings(tick).unwrap();
        other.age_buildings(tick).unwrap();
        assert!(condition(&limited) < condition(&other));
    }

    #[test]
    fn developers_count_with_less_rent() {
        let mut city = town();
        pass(&mut city, 1);
        let kind = crate::definitions::Definitions::stock().buildings().iter();
        let kind = kind.clone().find(|it| it.zone == ZoneKind::Residential);
        let rent = |city: &mut City| {
            let access = city.person_accessibility();
            let (prices, leisure) = (city.land_prices(access), city.leisure());
            let mut cells = 0..city.world.terrain().buildable.len();
            let lot = cells.find_map(|cell| {
                let lot = city.plots.lot_at(cell)?;
                (lot.zone == ZoneKind::Residential).then_some(lot)
            });
            let plot = city.plot(lot.unwrap(), &prices, access, &leisure);
            plot.on_lot(kind.unwrap()).achievable_rent
        };
        let before = rent(&mut city);
        city.limit_rents(Some(Rise::None));
        assert!((rent(&mut city) / before - 0.9).abs() < 1e-9);
    }

    #[test]
    fn the_city_sets_the_rents_of_its_own_homes() {
        let mut city = town();
        pass(&mut city, 1);
        city.limit_rents(Some(Rise::TwoPercent));
        let known = city.saved().city.rent_limit.unwrap().buildings.len();
        assert_eq!(known, city.market().buildings().count());
        let public = city.market().buildings().next().unwrap().0.address;
        city.rent_limit.follow(&BTreeMap::new(), city.tick);
        assert_eq!(city.rent_limit.most(public, city.tick), None);
    }

    #[test]
    fn a_loaded_city_goes_on_with_its_limit() {
        let mut city = town();
        pass(&mut city, 1);
        city.limit_rents(Some(Rise::TwoPercent));
        pass(&mut city, 3);
        for _ in 0..20 {
            city.step().unwrap();
        }
        let mut loaded = again(&city);
        assert_eq!(loaded.rent_limit(), city.rent_limit());
        pass(&mut city, 6);
        pass(&mut loaded, 6);
        assert_eq!(loaded.rent_limit(), city.rent_limit());
        let mut save = serde_json::to_value(city.saved()).unwrap();
        let buildings = save["rentLimit"]["buildings"].as_object_mut().unwrap();
        buildings.values_mut().next().unwrap()["rent"] = (-5.0).into();
        assert!(City::load(save.to_string().as_bytes()).is_err());
    }
}

#[cfg(test)]
mod covenant_tests {
    use super::*;
    use crate::rent_assistance::Help;
    use crate::rent_limit::{CovenantQuote, CovenantRefusal};

    fn fixture() -> (City, usize, CovenantQuote, u32) {
        let mut city = City::living().ok().unwrap();
        city.assist_renters(Help::Full);
        let (cell, quote, renter) = (0..1000)
            .find_map(|_| {
                city.step().unwrap();
                city.households().at_home().find_map(|(home, household)| {
                    let cell = home.address.cell;
                    let quote = city.rent_covenant_quote(cell).ok()?;
                    let offer = city.market().offer(home.address, home.tenure)?;
                    (home.tenure == Tenure::Renter
                        && home.band == crate::homes::Band::Lower
                        && offer.monthly_cost > offer.cost_for(home.band)
                        && offer.monthly_cost - offer.cost_for(home.band)
                            < crate::rent_assistance::MOST_AID)
                        .then_some((cell, quote, household.number))
                })
            })
            .expect("Living City has a private rental");
        (city, cell, quote, renter)
    }

    fn bytes(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn covenant_changes_real_tenant_bill_and_landlord_receipt_without_new_money() {
        let (mut city, cell, quote, renter) = fixture();
        let ordinary = city.household_month(renter).unwrap().home_cost;
        let address = Address::new(cell, city.world.terrain().grid.width);
        let prior_offer = city.market().offer(address, Tenure::Renter).unwrap();
        let offered = prior_offer.monthly_cost;
        let old_aid = offered - prior_offer.cost_for(crate::homes::Band::Lower);
        assert!(old_aid > 0.0);
        let before = bytes(&city);
        assert_eq!(
            city.apply_rent_covenant(
                cell,
                quote.identity,
                quote.gross_cents + 1,
                quote.first_bill,
                3
            ),
            Err(CovenantRefusal::TermsChanged)
        );
        assert_eq!(
            city.apply_rent_covenant(cell, quote.identity, quote.gross_cents, quote.first_bill, 2),
            Err(CovenantRefusal::InvalidTerm)
        );
        assert_eq!(
            city.apply_rent_covenant(
                cell,
                quote.identity + 1,
                quote.gross_cents,
                quote.first_bill,
                3
            ),
            Err(CovenantRefusal::TermsChanged)
        );
        assert_eq!(
            city.apply_rent_covenant(
                cell,
                quote.identity,
                quote.gross_cents,
                quote.first_bill + 50,
                3
            ),
            Err(CovenantRefusal::TermsChanged)
        );
        assert_eq!(bytes(&city), before);
        let treasury = serde_json::to_value(city.saved().city.treasury).unwrap();
        let mut expected_prices = city.saved().city.home_prices.unwrap();
        city.apply_rent_covenant(cell, quote.identity, quote.gross_cents, quote.first_bill, 3)
            .unwrap();
        // The only changed quote field is the selected building's ceiling.
        let grid = city.world.terrain().grid;
        let selected = expected_prices
            .buildings
            .iter_mut()
            .find(|price| grid.cell_at(price.x, price.y) == Some(cell))
            .unwrap();
        let cap = (quote.gross_cents * 90 / 100) as f64 / 100.0;
        selected.most_rent = Some(selected.most_rent.map_or(cap, |old| old.min(cap)));
        assert_eq!(city.saved().city.home_prices.unwrap(), expected_prices);
        let covenant = city.rent_covenant_at(cell).unwrap();
        assert_eq!(covenant.cap_cents(), quote.gross_cents * 90 / 100);
        let capped = city
            .market()
            .offer(
                crate::homes::Address::new(cell, city.world.terrain().grid.width),
                Tenure::Renter,
            )
            .unwrap();
        assert!(capped.monthly_cost < offered);
        assert!(capped.monthly_cost <= covenant.cap_cents() as f64 / 100.0);
        let current_aid = capped.monthly_cost - capped.cost_for(crate::homes::Band::Lower);
        assert!(current_aid < old_aid);
        let expected_aid =
            crate::rent_assistance::aid(Help::Full, capped.monthly_cost, city.incomes());
        assert_eq!(round(current_aid * 100.0), round(expected_aid * 100.0));
        assert!(city.household_month(renter).unwrap().home_cost <= ordinary);
        assert_eq!(
            serde_json::to_value(city.saved().city.treasury).unwrap(),
            treasury
        );
        let signed = bytes(&city);
        let entry = city.journal().entries().last().unwrap();
        assert!(
            serde_json::to_string(&entry.edit)
                .unwrap()
                .contains("applyRentCovenant")
        );
        let mut replayed = City::load(&before).unwrap();
        assert!(replayed.redo(&entry.edit));
        assert!(
            bytes(&replayed) == signed,
            "full-save journal replay differs"
        );
        assert_eq!(
            city.apply_rent_covenant(cell, quote.identity, quote.gross_cents, quote.first_bill, 3),
            Err(CovenantRefusal::AlreadyActive)
        );
        assert_eq!(bytes(&city), signed);
        let mut restored = City::load(&signed).unwrap();
        let earlier = city.property().home_market.rent_collected();
        while city.tick < quote.first_bill {
            city.step().unwrap();
            restored.step().unwrap();
        }
        let month = city.households().books().month;
        assert_eq!(
            city.property().home_market.rent_collected() - earlier,
            month.rent + month.rent_aid
        );
        assert_eq!(city.households().books().sum(), 0);
        assert!(
            bytes(&city) == bytes(&restored),
            "full-save continuation differs"
        );
        let expiry = covenant.expires_at();
        while city.tick < expiry - 1 {
            city.step().unwrap();
            restored.step().unwrap();
        }
        assert_eq!(city.rent_covenant_at(cell), Some(covenant));
        city.step().unwrap();
        restored.step().unwrap();
        assert!(
            bytes(&city) == bytes(&restored),
            "full-save continuation differs"
        );
        assert!(city.rent_covenant_at(cell).is_none());
        assert!(city.saved().city.rent_covenants.is_empty());
    }

    #[test]
    fn covenant_save_rejects_duplicate_impossible_term_or_replaced_identity() {
        let (mut city, cell, quote, _) = fixture();
        assert!(city.saved().city.rent_covenants.is_empty());
        city.apply_rent_covenant(cell, quote.identity, quote.gross_cents, quote.first_bill, 6)
            .unwrap();
        for problem in 0..5 {
            let mut save = city.saved();
            match problem {
                0 => {
                    let duplicate = save.city.rent_covenants[0];
                    save.city.rent_covenants.push(duplicate);
                }
                1 => save.city.rent_covenants[0].months = 2,
                2 => save.city.rent_covenants[0].gross_cents = 0,
                3 => save.city.rent_covenants[0].generation += 1,
                _ => save.city.rent_covenants[0].signed_tick = city.tick + 1,
            }
            assert!(matches!(
                City::load(&serde_json::to_vec(&save).unwrap()),
                Err(crate::city::CityError::Damaged("rent covenant"))
            ));
        }
        let id = city.buildings().id_at(cell).unwrap();
        city.tear_down(cell).unwrap();
        assert!(city.buildings().cell_of(id).is_none());
        assert!(city.rent_covenant_at(cell).is_none());
        assert!(city.saved().city.rent_covenants.is_empty());
        assert!(City::load(&bytes(&city)).is_ok());
    }
}
