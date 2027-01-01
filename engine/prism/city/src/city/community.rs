//! Groups of neighbors in a city, and what they cost.

use super::features::InCity;
use super::{City, CityError};
use crate::community::{Community, Neighbors, Support, price, would_join};

impl InCity for Community {
    const REFUSED: CityError = CityError::Damaged("community");

    fn read(&self, city: &City) -> Neighbors {
        // Stress takes long to find out, and does not matter if there are no groups.
        let is_there = *self != Self::default();
        Neighbors {
            residents: city.population(),
            stressed: if is_there {
                city.stress().0.share()
            } else {
                0.0
            },
        }
    }
}

impl City {
    pub fn community(&self) -> &Community {
        &self.features.community
    }

    /// Helps groups of neighbors in this way from now on.
    pub(super) fn do_support_groups(&mut self, support: Support) {
        self.features.community.give(support);
    }

    /// What it costs in a month to help them in this way.
    pub fn groups_cost(&self, support: Support) -> f64 {
        self.population() * price(support)
    }

    /// The share of residents who would be in a group after a long time as things are now.
    pub fn future_members(&self, support: Support) -> f64 {
        would_join(support, self.stress().0.share())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn neighbors_help_each_other_and_the_city_pays() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 900);
        let before = city.stress().0;
        assert!(before.stressed_households > 1.0);
        assert_eq!(city.pass_month_of::<Community>(), 0.0);
        city.support_groups(Support::Staff);
        assert_eq!(city.stress().0, before);
        assert_eq!(city.pass_month_of::<Community>(), city.population() * 0.9);
        for _ in 0..60 {
            city.pass_month_of::<Community>();
        }
        let after = city.stress().0;
        assert!(after.stressed_households < before.stressed_households);
        assert_eq!(after.households, before.households);
        assert!(city.future_members(Support::Staff) > city.future_members(Support::Rooms));
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"community\""));
        city.support_groups(Support::Rooms);
        pass(&mut city, 130);
        assert!(city.community().members() > 0.0);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.community(), city.community());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["community"]["members"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("community")));
    }
}
