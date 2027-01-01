//! Sports and classes that the city offers in its parks.

use prism_domain::park_programs::SavedParkPrograms;

use super::City;
use super::features::InCity;
use crate::features::Feature;

/// What they cost in a month for each visitor that a park has room for.
pub const PRICE: f64 = 0.15;
/// How much more parks are worth to people who live near.
pub const GAIN: f64 = 0.25;
/// How much more visitors wear them down.
pub const WEAR: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParkPrograms {
    are_offered: bool,
}

impl Feature for ParkPrograms {
    type Saved = SavedParkPrograms;
    /// What the city pays for them.
    type Reads = f64;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedParkPrograms { are_offered } = saved;
        Self { are_offered }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedParkPrograms {
            are_offered: self.are_offered,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        true
    }

    fn pass_month(&mut self, price: f64) -> f64 {
        if self.are_offered { price } else { 0.0 }
    }
}

impl ParkPrograms {
    pub fn are_offered(&self) -> bool {
        self.are_offered
    }

    /// What parks are worth, compared to those without programs.
    pub(crate) fn worth(&self) -> f64 {
        if self.are_offered { 1.0 + GAIN } else { 1.0 }
    }

    /// How much visitors wear them down, compared to the same.
    pub(crate) fn wear(&self) -> f64 {
        if self.are_offered { 1.0 + WEAR } else { 1.0 }
    }
}

impl InCity for ParkPrograms {
    fn read(&self, city: &City) -> f64 {
        city.park_programs_price()
    }
}

impl City {
    pub fn park_programs(&self) -> &ParkPrograms {
        &self.features.park_programs
    }

    pub(super) fn do_offer_park_programs(&mut self, are_offered: bool) {
        self.features.park_programs.are_offered = are_offered;
    }

    /// What programs in all parks cost in a month.
    pub fn park_programs_price(&self) -> f64 {
        let room = self.parks().list().map(|it| it.1.definition().capacity);
        room.fold(0.0, |sum, it| sum + it) * PRICE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The living town with a park beside homes.
    fn town() -> City {
        let mut city = City::living().ok().unwrap();
        city.treasury.credit(100_000.0, "Test".into());
        let width = city.world.terrain().grid.width;
        let cells = 0..city.world.terrain().grid.len();
        let has_park = |cell: usize| {
            let (x, y) = ((cell % width) as f64, (cell / width) as f64);
            let mut next = city.clone();
            let is_built = next
                .place_park(crate::parks::ParkKind::PocketPark, x, y)
                .is_ok();
            let is_visited = is_built && next.park_access().list()[0].visitors > 0.0;
            is_visited.then_some(next)
        };
        cells.into_iter().find_map(has_park).unwrap()
    }

    #[test]
    fn parks_are_worth_more_but_wear_faster() {
        let usual = town();
        let mut city = usual.clone();
        city.offer_park_programs(true);
        let worth = |city: &City| city.park_access().list()[0].worth;
        assert!((worth(&city) / worth(&usual) - 1.0 - GAIN).abs() < 1e-9);
        let cell = city.park_access().list()[0].cell;
        let worn = |city: &City| {
            let mut city = city.clone();
            city.wear_parks();
            city.parks().wear(cell)
        };
        assert!(worn(&city) > worn(&usual));
        assert!(city.park_programs_price() > 0.0);
        let mut programs = *city.park_programs();
        assert_eq!(programs.pass_month(18.0), 18.0);
        assert_eq!(ParkPrograms::default().pass_month(18.0), 0.0);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let save = |city: &City| serde_json::to_vec(&city.saved()).unwrap();
        let mut city = town();
        assert!(
            !String::from_utf8(save(&city))
                .unwrap()
                .contains("parkPrograms")
        );
        city.offer_park_programs(true);
        let mut loaded = City::load(&save(&city)).unwrap();
        for _ in 0..200 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["parkPrograms"]["areOffered"] = serde_json::json!(false);
        assert!(City::load(bad.to_string().as_bytes()).is_err());
    }
}
