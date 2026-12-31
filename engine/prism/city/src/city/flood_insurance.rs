//! Insures the buildings of a city against floods.

use std::collections::BTreeSet;

use prism_domain::buildings::{Building, BuildingStatus, Lifecycle};
use prism_domain::compat::city_save::Settlement;

use super::City;
use crate::flood_insurance::{Cover, Damage, FloodInsurance, premium, share};
use crate::wear::restore;

/// Whether insurers count it as a building. They do not insure building sites.
pub(super) fn is_insured(building: &Building) -> bool {
    use BuildingStatus::{Abandoned, Occupied, Renovation, Vacant};
    matches!(building.status, Occupied | Vacant | Abandoned | Renovation)
}

/// What the parts of a building lack until they are as new.
pub(super) fn missing(building: &Building) -> Damage {
    parts(&building.lifecycle).map(|it| 100.0 - it)
}

fn parts(state: &Lifecycle) -> Damage {
    [
        state.structural_condition,
        state.systems_condition,
        state.exterior_condition,
    ]
}

impl City {
    pub fn flood_insurance(&self) -> &FloodInsurance {
        &self.flood_insurance
    }

    /// Less cover counts at once, more only after some time.
    pub(super) fn do_insure_against_floods(&mut self, cover: Cover) {
        self.flood_insurance.choose(cover, self.tick);
    }

    /// What cover costs each month as the city is now.
    pub fn flood_premium(&self, cover: Cover) -> f64 {
        if cover == Cover::None {
            return 0.0;
        }
        let risks = self.flood_risks();
        let standing = self.buildings.standing().iter();
        let at_risk = standing.filter(|it| is_insured(it)).filter_map(|it| {
            let depth = *risks.get(&self.cell_of(it)?)?;
            Some((it.gross_floor_area_m2 * self.flood_weakness(it), depth))
        });
        premium(cover, at_risk)
    }

    /// Ends the insurance of a city that did not pay all its bills.
    pub(crate) fn check_flood_insurance(&mut self, settlement: &Settlement) {
        if settlement.unpaid_operating_cost > 0.0 {
            self.flood_insurance.lapse();
        }
    }

    /// Tells insurers what a building lost under water, and notes what they do not cover.
    pub(super) fn report_flood_damage(&mut self, at: usize, before: &Lifecycle) {
        let building = &self.buildings.standing()[at];
        if is_insured(building) {
            let (old, new) = (parts(before), parts(&building.lifecycle));
            let lost = std::array::from_fn(|it| old[it] - new[it]);
            self.flood_insurance.report(&building.id, lost);
            let left = 1.0 - share(self.flood_insurance.in_force());
            self.reconstruction
                .report(&building.id, lost.map(|it| it * left));
        }
    }

    /// A round of the insurers: cover begins, and they repair buildings when no water is
    /// in the way.
    pub(crate) fn repair_flood_damage(&mut self) {
        if self.flood_insurance == FloodInsurance::default() {
            return;
        }
        self.settle_buildings();
        let standing = self.buildings.standing().iter();
        let insured = standing.filter(|it| is_insured(it));
        let insured: BTreeSet<_> = insured.map(|it| it.id.as_str()).collect();
        let tick = self.tick;
        self.flood_insurance
            .start_round(tick, |id| insured.contains(id));
        if self.flood_insurance.claims() == 0 || self.flood().is_some() {
            return;
        }
        for at in 0..self.buildings.standing().len() {
            let building = &self.buildings.standing()[at];
            // Those who renovate a building are in the way, too.
            if building.status == BuildingStatus::Renovation {
                continue;
            }
            let repaired = self.flood_insurance.repair(&building.id, missing(building));
            if repaired != [0.0; 3] {
                let building = self.buildings.edit(at);
                building.lifecycle = restore(&building.lifecycle, repaired);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::floods::tests::{before_flood, worst_condition};
    use crate::flood_insurance::WAIT;
    use crate::floods::Flood;

    /// A town at the river that has had cover for some time, just before a high flood.
    fn insured(cover: Cover) -> (City, Flood) {
        let mut city = before_flood();
        let tick = city.tick;
        city.tick -= WAIT + 10;
        city.insure_against_floods(cover);
        city.tick = tick;
        let flood = Flood::coming(city.fate(), tick).unwrap();
        (city, flood)
    }

    fn again(city: &City) -> City {
        City::load(&serde_json::to_vec(&city.saved()).unwrap()).unwrap()
    }

    fn at(mut city: City, tick: u64) -> City {
        while city.tick < tick {
            city.step().unwrap();
        }
        city
    }

    #[test]
    fn insurers_repair_what_a_flood_damaged() {
        let results = [Cover::None, Cover::Half, Cover::Full].map(|cover| {
            let (city, flood) = insured(cover);
            // Repairs begin with the round that ends the flood.
            let city = at(city, flood.end - 1);
            let wet = worst_condition(&city);
            let claims = city.flood_insurance().claims();
            assert_eq!(claims > 0, cover != Cover::None);
            let city = at(city, flood.end + 250);
            assert_eq!(city.flood_insurance().claims(), 0);
            (wet, worst_condition(&city))
        });
        let [none, half, full] = results;
        // The water does the same to all of them.
        assert!((none.0 - full.0).abs() < 1.0, "{results:?}");
        assert!(half.1 > none.1 + 1.0, "{results:?}");
        assert!(full.1 > half.1 + 1.0, "{results:?}");
    }

    #[test]
    fn premiums_are_paid_and_barriers_make_them_lower() {
        let (city, flood) = insured(Cover::Full);
        // Cover begins with a round, which comes after the bills of a month.
        let mut city = at(city, flood.start);
        let full = city.flood_premium(Cover::Full);
        assert!(full > 0.0);
        assert_eq!(city.flood_premium(Cover::Half) * 2.0, full);
        assert_eq!(city.flood_premium(Cover::None), 0.0);

        let services = |city: City| {
            let month = city.tick - city.tick % 50 + 50;
            at(city, month).last_settlement().service_operating_cost
        };
        let paid = services(again(&city));
        let mut without = again(&city);
        without.insure_against_floods(Cover::None);
        let difference = paid - services(without);
        assert!(
            (difference - full).abs() < full * 0.1,
            "{difference} {full}"
        );

        city.put_up_flood_barriers(true);
        assert!(city.flood_premium(Cover::Full) < full);
    }

    #[test]
    fn a_flood_that_is_known_is_not_covered() {
        let mut city = before_flood();
        let flood = Flood::coming(city.fate(), city.tick).unwrap();
        city.tick = flood.start - crate::floods::NOTICE;
        city.insure_against_floods(Cover::Full);
        city.tick = flood.start - 1;
        let city = at(city, flood.end);
        assert_eq!(city.flood_insurance().claims(), 0);
        assert_eq!(city.flood_insurance().in_force(), Cover::None);
    }

    #[test]
    fn a_city_without_money_loses_its_cover() {
        let (mut city, _) = insured(Cover::Full);
        city.step().unwrap();
        assert_eq!(city.flood_insurance().in_force(), Cover::Full);
        let unpaid = Settlement {
            unpaid_operating_cost: 1.0,
            ..*city.last_settlement()
        };
        city.check_flood_insurance(&unpaid);
        assert!(city.flood_insurance().has_lapsed());
    }

    #[test]
    fn a_loaded_city_goes_on_with_its_repairs() {
        let (city, flood) = insured(Cover::Half);
        let mut city = at(city, flood.end + 20);
        assert!(city.flood_insurance().claims() > 0);
        let save = serde_json::to_value(city.saved()).unwrap();
        assert!(save["floodInsurance"]["damage"].is_object());
        let mut loaded = again(&city);
        for _ in 0..200 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(city.flood_insurance(), loaded.flood_insurance());
        assert_eq!(worst_condition(&city), worst_condition(&loaded));
        assert!(city.flood_insurance().claims() == 0);

        let mut bad = save.clone();
        bad["floodInsurance"]["damage"]["building:nowhere"] = serde_json::json!([1, 1, 1]);
        assert!(City::load(bad.to_string().as_bytes()).is_err());
    }
}
