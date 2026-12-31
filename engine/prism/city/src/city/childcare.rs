//! Childcare centers, and the parents who stay home when a child has no place.

use super::{City, PlaceRefusal};
use crate::childcare::{CONSTRUCTION_COST, LABEL, PlacesRefusal, care};

impl City {
    pub fn childcare(&self) -> &crate::childcare::Childcare {
        &self.childcare
    }

    /// Builds one at these coordinates and pays for it.
    pub(super) fn do_place_childcare(&mut self, x: f64, y: f64) -> Result<(), PlaceRefusal> {
        let cell = self.free_cell(x, y)?;
        self.treasury
            .try_debit(CONSTRUCTION_COST, format!("Build {LABEL}"))
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.childcare.open(cell);
        Ok(())
    }

    /// Changes how many places the center in a cell has.
    pub(super) fn do_set_childcare_places(
        &mut self,
        cell: usize,
        places: u32,
    ) -> Result<(), PlacesRefusal> {
        self.childcare.set_places(cell, places)
    }

    /// The places that children can have now. A city that does not pay all its bills has
    /// staff for fewer.
    pub fn open_places(&self) -> f64 {
        self.childcare.open_places(self.services.payment_ratio())
    }

    /// How many children have a place.
    pub fn covered_children(&self) -> f64 {
        self.care().covered
    }

    /// Adults who stay home because a child of theirs has no place.
    pub fn parents_at_home(&self) -> f64 {
        self.care().at_home
    }

    /// Who has a place, and who stays home.
    pub(crate) fn care(&self) -> crate::childcare::Care {
        care(&self.households, self.open_places())
    }

    /// Everyone, with those who stay home for a child counted as at home.
    pub fn people(&self) -> crate::households::PeopleSummary {
        self.households.summary_staying(&self.care().staying)
    }

    /// Gives every child a place, for tests of other rules that need the workers.
    #[cfg(test)]
    pub(crate) fn cover_children(&mut self) {
        let width = self.world.terrain().grid.width;
        while self.open_places() < self.children() {
            let cell = (0..self.world.terrain().buildable.len()).find(|&cell| {
                let (x, y) = ((cell % width) as f64, (cell / width) as f64);
                self.place_childcare(x, y).is_ok()
            });
            let Some(cell) = cell else { break };
            let _ = self.set_childcare_places(cell, 80);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::childcare::{monthly_cost, staff};
    use crate::parks::ParkKind;
    use crate::zones::Zoning;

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

    fn free_site(city: &City) -> (f64, f64) {
        let width = city.world.terrain().grid.width;
        let mut trial = again(city);
        (0..city.world.terrain().buildable.len())
            .map(|cell| ((cell % width) as f64, (cell / width) as f64))
            .find(|&(x, y)| trial.place_childcare(x, y).is_ok())
            .expect("room for childcare")
    }

    fn living() -> City {
        City::living().ok().unwrap()
    }

    /// Goes to the next time that jobs are filled.
    fn next_shift(city: &mut City) {
        let tick = city.tick - city.tick % 50 + 50;
        step_to(city, tick);
    }

    #[test]
    fn children_without_a_place_keep_a_parent_from_work() {
        let mut city = living();
        next_shift(&mut city);
        let children = city.children();
        assert!(children > 0.0, "{children}");
        assert_eq!(city.open_places(), 0.0);
        let at_home = city.parents_at_home();
        assert!(at_home > 0.0, "{at_home}");
        let usual = city.households().workforce();
        let looking = city.economy().employment().workforce;
        assert_eq!(
            looking + at_home as u64,
            usual,
            "{looking} {at_home} {usual}"
        );
        assert!(looking < usual, "{looking} {usual}");
    }

    #[test]
    fn places_let_parents_look_for_work() {
        let mut with = living();
        let (x, y) = free_site(&with);
        with.place_childcare(x, y).unwrap();
        let cell = with.childcare().list().next().unwrap().0;
        with.set_childcare_places(cell, 80).unwrap();
        let mut without = again(&living());
        for city in [&mut with, &mut without] {
            next_shift(city);
        }
        assert!(with.open_places() >= 80.0);
        assert!(with.parents_at_home() < without.parents_at_home());
        assert!(with.economy().employment().workforce > without.economy().employment().workforce);
    }

    #[test]
    fn a_city_that_does_not_pay_its_bills_has_fewer_places() {
        let mut care = crate::childcare::Childcare::default();
        assert_eq!(care.open_places(1.0), 0.0);
        care.open(5);
        care.open(7);
        care.set_places(7, 80).unwrap();
        assert_eq!(care.open_places(1.0), 100.0);
        assert_eq!(care.open_places(0.505), 50.0);
        assert_eq!(care.open_places(0.0), 0.0);
        assert_eq!(care.open_places(f64::NAN), 0.0);
    }

    #[test]
    fn childcare_costs_money_and_employs_residents() {
        let mut with = living();
        let mut without = again(&with);
        let (x, y) = free_site(&with);
        let cash = with.treasury.balance();
        with.place_childcare(x, y).unwrap();
        assert_eq!(with.treasury.balance(), cash - CONSTRUCTION_COST);
        let cell = with.childcare().list().next().unwrap().0;
        with.set_childcare_places(cell, 80).unwrap();
        for city in [&mut with, &mut without] {
            step_to(city, 150);
        }
        let bill = |city: &City| city.last_settlement().facility_operating_cost;
        assert!((bill(&with) - bill(&without) - monthly_cost(80)).abs() < 1.0);
        assert!(staff(20) < staff(40) && staff(40) < staff(80));
        assert!(monthly_cost(20) < monthly_cost(40) && monthly_cost(40) < monthly_cost(80));
    }

    #[test]
    fn what_is_refused_changes_nothing() {
        let mut city = living();
        let (x, y) = free_site(&city);
        city.place_childcare(x, y).unwrap();
        let cell = city.childcare().list().next().unwrap().0;
        let before = save(&city);
        assert_eq!(
            city.set_childcare_places(cell, 30),
            Err(PlacesRefusal::Number)
        );
        assert_eq!(
            city.set_childcare_places(0, 20),
            Err(PlacesRefusal::NoCenter)
        );
        assert_eq!(city.place_childcare(x, y), Err(PlaceRefusal::Occupied));
        assert_eq!(
            city.place_childcare(-1.0, y),
            Err(PlaceRefusal::Unbuildable)
        );
        assert!(before == save(&city));
        assert!(!city.can_be_zoned(cell, Zoning::Residential));
        assert!(city.place_park(ParkKind::PocketPark, x, y).is_err());
        assert!(city.place_shelter(x, y).is_err());
        assert_eq!(city.tear_down(cell), Ok(crate::city::Cleared::Childcare));
        assert!(city.can_be_zoned(cell, Zoning::Residential));
        assert!(city.saved().city.childcare.is_none());
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash - 10.0, "Test".into()).unwrap();
        let before = save(&city);
        assert_eq!(
            city.place_childcare(x, y),
            Err(PlaceRefusal::InsufficientFunds)
        );
        assert!(before == save(&city));
        let _ = LABEL;
    }

    #[test]
    fn a_loaded_city_with_childcare_goes_on_in_the_same_way() {
        let mut city = living();
        let (x, y) = free_site(&city);
        city.place_childcare(x, y).unwrap();
        step_to(&mut city, 20);
        let text = save(&city);
        let mut loaded = City::load(&text).ok().unwrap();
        assert!(text == save(&loaded));
        for city in [&mut city, &mut loaded] {
            step_to(city, 80);
        }
        assert!(save(&city) == save(&loaded));
        assert_eq!(city.parents_at_home(), loaded.parents_at_home());
    }

    #[test]
    fn a_save_without_childcare_opens_with_none() {
        let city = living();
        assert!(city.saved().city.childcare.is_none());
        let loaded = again(&city);
        assert!(loaded.childcare().list().next().is_none());
        assert_eq!(loaded.open_places(), 0.0);
    }

    #[test]
    fn saves_with_impossible_childcare_are_refused() {
        let mut city = living();
        let (x, y) = free_site(&city);
        city.place_childcare(x, y).unwrap();
        let cell = city.childcare().list().next().unwrap().0;
        let width = city.world.terrain().grid.width;
        let (x, y) = ((cell % width) as f64, (cell / width) as f64);
        let shelter = free_site(&city);
        city.place_shelter(shelter.0, shelter.1).unwrap();
        let good = serde_json::to_value(city.saved()).unwrap();
        let load = |childcare: serde_json::Value| {
            let mut save = good.clone();
            save["childcare"] = childcare;
            City::load(&serde_json::to_vec(&save).unwrap())
        };
        let here = serde_json::json!({ "x": x, "y": y, "places": 40 });
        assert!(load(serde_json::json!([here])).is_ok());
        for childcare in [
            serde_json::json!([here, here]),
            serde_json::json!([{ "x": x, "y": y, "places": 30 }]),
            serde_json::json!([{ "x": x, "y": y, "places": -20 }]),
            serde_json::json!([{ "x": shelter.0, "y": shelter.1, "places": 20 }]),
            serde_json::json!([{ "x": 1e4, "y": y, "places": 20 }]),
            serde_json::json!({}),
        ] {
            assert!(load(childcare.clone()).is_err(), "{childcare}");
        }
    }
}
