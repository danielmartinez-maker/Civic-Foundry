//! Taxis that the city licenses. Who has no car, or finds no place to park, can call one.

use prism_domain::taxis::SavedTaxis;

use super::City;
use super::features::InCity;
use crate::features::Feature;
use crate::travel::TaxiOffer;

pub use prism_domain::taxis::Licenses;

/// What a ride costs, and how much more for each cell.
pub const FARE: f64 = 1.0;
pub const FARE_PER_CELL: f64 = 0.1;

/// How many ticks people wait for one, if there are any.
pub fn wait(licenses: Licenses) -> Option<f64> {
    match licenses {
        Licenses::None => None,
        Licenses::Few => Some(16.0),
        Licenses::Many => Some(6.0),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Taxis {
    licenses: Licenses,
    /// People who took one in this month so far, and in the last one.
    rides: f64,
    last_rides: f64,
}

impl Feature for Taxis {
    type Saved = SavedTaxis;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedTaxis {
            licenses,
            rides,
            last_rides,
        } = saved;
        Self {
            licenses,
            rides,
            last_rides,
        }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedTaxis {
            licenses: self.licenses,
            rides: self.rides,
            last_rides: self.last_rides,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        let is_count = |it: f64| it.is_finite() && it >= 0.0;
        is_count(self.rides) && is_count(self.last_rides)
    }

    /// Passengers pay for taxis, so the city pays nothing.
    fn pass_month(&mut self, (): ()) -> f64 {
        self.last_rides = std::mem::take(&mut self.rides);
        0.0
    }
}

impl Taxis {
    pub fn licenses(&self) -> Licenses {
        self.licenses
    }

    /// How many people took one in the last month.
    pub fn last_rides(&self) -> f64 {
        self.last_rides
    }

    /// What people can count on who leave now.
    pub(crate) fn offer(&self) -> Option<TaxiOffer> {
        Some(TaxiOffer {
            wait: wait(self.licenses)?,
            fare: FARE,
            per_cell: FARE_PER_CELL,
        })
    }

    pub(super) fn note(&mut self, people: f64) {
        self.rides += people;
    }
}

impl InCity for Taxis {
    fn read(&self, _: &City) {}
}

impl City {
    pub fn taxis(&self) -> &Taxis {
        &self.features.taxis
    }

    pub(super) fn do_license_taxis(&mut self, licenses: Licenses) {
        self.features.taxis.licenses = licenses;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn people_without_a_car_get_around_in_taxis() {
        let after = |licenses| {
            let mut city = City::living().ok().unwrap();
            city.license_taxis(licenses);
            pass(&mut city, 250);
            city
        };
        let [none, few, many] = [Licenses::None, Licenses::Few, Licenses::Many].map(after);
        assert_eq!(none.taxis(), &Taxis::default());
        let rides = |city: &City| city.taxis().last_rides();
        assert!(rides(&few) > 0.0 && rides(&many) > rides(&few));
        assert!(
            !String::from_utf8(save(&none))
                .unwrap()
                .contains("\"taxis\"")
        );
        // No taxi has a part of somebody in it.
        assert_eq!(rides(&many).fract(), 0.0);
    }

    #[test]
    fn a_city_without_licenses_forgets_its_taxis() {
        let mut taxis = Taxis {
            licenses: Licenses::None,
            rides: 3.0,
            last_rides: 7.0,
        };
        assert_eq!(taxis.offer(), None);
        assert_eq!(taxis.pass_month(()), 0.0);
        assert_eq!(taxis.last_rides(), 3.0);
        taxis.pass_month(());
        assert_eq!(taxis.saved(), None);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        city.license_taxis(Licenses::Many);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.taxis(), city.taxis());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["taxis"]["rides"] = serde_json::json!(-1);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("taxis")));
    }
}
