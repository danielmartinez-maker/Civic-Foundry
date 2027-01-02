//! Groups of neighbors in a city, and what they cost.

use super::City;
use super::features::InCity;
use crate::community::{Community, Neighbors, Support, price, would_join};

impl InCity for Community {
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
    fn district_association_partitions_actual_residents_and_preserves_membership() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 900);
        let residents = city.households.people_by_cell();
        let cells: Vec<_> = residents
            .iter()
            .filter(|(_, people)| **people > 0.0)
            .map(|(&cell, _)| cell)
            .collect();
        assert!(cells.len() >= 2);
        let inside = cells[0];
        let outside = cells[1];
        let expected_residents = residents[&inside];
        let other_residents = residents[&outside];
        let first = city.draw_area(None, &[inside]).unwrap();
        let second = city.draw_area(None, &[outside]).unwrap();
        let before = save(&city);
        assert!(city.choose_community_area(Some(999)).is_err());
        assert_eq!(save(&city), before);
        city.choose_community_area(Some(first)).unwrap();
        city.support_groups(Support::Staff);
        assert_eq!(city.groups_cost(Support::Staff), expected_residents * 0.9);
        assert_eq!(city.pass_month_of::<Community>(), expected_residents * 0.9);
        for _ in 0..60 {
            city.pass_month_of::<Community>();
        }
        let share = city.community().members();
        assert!(share > 0.0);
        assert_eq!(city.community_members_at(inside), share);
        assert_eq!(city.community_members_at(outside), 0.0);
        let funded = save(&city);
        assert!(city.choose_community_area(Some(second)).is_err());
        assert_eq!(save(&city), funded);
        city.support_groups(Support::None);
        assert!(city.choose_community_area(None).is_err());
        assert_eq!(city.pass_month_of::<Community>(), 0.0);
        let share = city.community().members();
        city.draw_area(Some(first), &[outside]).unwrap();
        assert!(
            (city.community().members() * (expected_residents + other_residents)
                - share * expected_residents)
                .abs()
                < 1e-9
        );
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(save(&loaded), save(&city));
        pass(&mut city, 50);
        pass(&mut loaded, 50);
        assert_eq!(save(&loaded), save(&city));
        city.remove_area(first).unwrap();
        assert_eq!(city.community().members(), 0.0);
        assert_eq!(city.community().support(), Support::None);
        assert_eq!(city.community().area(), None);
        assert_eq!(city.draw_area(None, &[inside]).unwrap(), first);
        assert_eq!(city.community_members_at(inside), 0.0);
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
