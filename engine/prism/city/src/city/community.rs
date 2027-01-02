//! Groups of neighbors in a city, and what they cost.

use super::City;
use super::features::InCity;
use crate::community::{Community, Neighbors, Support, price, would_join};
use crate::stress::Stress;
use std::collections::BTreeSet;

impl InCity for Community {
    fn read(&self, city: &City) -> Neighbors {
        // Stress takes long to find out, and does not matter if there are no groups.
        let is_there = *self != Self::default();
        Neighbors {
            residents: city.community_residents(),
            stressed: if is_there {
                city.community_stress()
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

    /// Actual selected area residents; unhoused residents have no painted home.
    pub fn community_residents(&self) -> f64 {
        let Some(area) = self.community().area() else {
            return self.population();
        };
        self.households
            .people_by_cell()
            .iter()
            .filter(|(cell, _)| self.areas.at(**cell) == Some(area))
            .fold(0.0, |sum, (_, people)| sum + people)
    }

    fn community_stress(&self) -> f64 {
        let (all, by_building) = self.stress();
        let Some(area) = self.community().area() else {
            return all.share();
        };
        let mut local = Stress::default();
        for (cell, stress) in by_building {
            if self.areas.at(cell) == Some(area) {
                local.include(&stress);
            }
        }
        local.share()
    }

    pub fn community_members_at(&self, cell: usize) -> f64 {
        if self
            .community()
            .area()
            .is_none_or(|area| self.areas.at(cell) == Some(area))
        {
            self.community().members()
        } else {
            0.0
        }
    }

    pub(super) fn do_choose_community_area(&mut self, area: Option<u32>) -> Result<(), String> {
        if area.is_some_and(|area| !self.areas.list().contains_key(&area)) {
            return Err("Choose an existing painted policy area.".to_owned());
        }
        if area == self.community().area() {
            return Ok(());
        }
        if self.community().support() != Support::None || self.community().members() > 0.0 {
            return Err("Turn off support and wait for existing modeled membership to wind down before changing scope.".to_owned());
        }
        self.features.community.set_area(area);
        Ok(())
    }

    pub(super) fn community_area_cells(&self) -> Option<BTreeSet<usize>> {
        let area = self.community().area()?;
        Some(self.areas.list().get(&area)?.cells.clone())
    }

    pub(super) fn rebase_community_area(&mut self, before: Option<BTreeSet<usize>>) {
        let Some(before) = before else {
            return;
        };
        let Some(after) = self.community_area_cells() else {
            self.features.community.clear_area();
            return;
        };
        if before == after {
            return;
        }
        let (mut overlap, mut residents) = (0.0, 0.0);
        for (&cell, &people) in self.households.people_by_cell().iter() {
            if after.contains(&cell) {
                residents += people;
                if before.contains(&cell) {
                    overlap += people;
                }
            }
        }
        self.features.community.rebase(overlap, residents);
    }

    /// Helps groups of neighbors in this way from now on.
    pub(super) fn do_support_groups(&mut self, support: Support) {
        self.features.community.give(support);
    }

    /// What it costs in a month to help them in this way.
    pub fn groups_cost(&self, support: Support) -> f64 {
        self.community_residents() * price(support)
    }

    /// The share of residents who would be in a group after a long time as things are now.
    pub fn future_members(&self, support: Support) -> f64 {
        would_join(support, self.community_stress())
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
        let stress_before = city.stress().1;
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
        let stress_after = city.stress().1;
        assert_eq!(stress_after[&outside], stress_before[&outside]);
        assert!(
            stress_after[&inside].stressed_households <= stress_before[&inside].stressed_households
        );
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
        let mut damaged = serde_json::to_value(city.saved()).unwrap();
        damaged["communityArea"] = serde_json::json!(999);
        assert_eq!(
            City::load(damaged.to_string().as_bytes()).err(),
            Some(CityError::Damaged("communityArea"))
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
