//! Tunnels in which crews reach the pipes and cables of power stations and water plants. They
//! need not dig first, so repairs take less time.

use prism_domain::service_tunnels::SavedServiceTunnels;

use super::City;
use super::features::InCity;
use crate::breakdowns::TICKS_PER_CHECK;
use crate::features::Feature;

/// What they cost in a month for each station and plant.
pub const PRICE: f64 = 45.0;
/// So much of them is dug in a month.
pub const GAIN: f64 = 0.1;
/// So much falls in or fills with water in a month if nobody looks after them.
pub const LOSS: f64 = 0.05;
/// The share of the time that crews save once all is dug.
pub const SAVED: f64 = 0.5;
/// Many small steps never add up exactly.
const CLOSE: f64 = 1e-9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ServiceTunnels {
    are_kept: bool,
    /// From 0 to 1.
    dug: f64,
}

impl Feature for ServiceTunnels {
    type Saved = SavedServiceTunnels;
    /// Stations and plants.
    type Reads = usize;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedServiceTunnels { are_kept, dug } = saved;
        Self { are_kept, dug }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedServiceTunnels {
            are_kept: self.are_kept,
            dug: self.dug,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        (0.0..=1.0).contains(&self.dug)
    }

    fn pass_month(&mut self, plants: usize) -> f64 {
        let dug = self.dug + if self.are_kept { GAIN } else { -LOSS };
        self.dug = if dug > 1.0 - CLOSE {
            1.0
        } else if dug < CLOSE {
            0.0
        } else {
            dug
        };
        if self.are_kept {
            plants as f64 * PRICE
        } else {
            0.0
        }
    }
}

impl ServiceTunnels {
    pub fn are_kept(&self) -> bool {
        self.are_kept
    }

    /// How much of them is ready, from 0 to 1.
    pub fn dug(&self) -> f64 {
        self.dug
    }

    /// How long a crew needs that usually needs so long. Crews are done at a check.
    pub fn repair_ticks(&self, usual: u64) -> u64 {
        let checks = (usual / TICKS_PER_CHECK) as f64 * (1.0 - SAVED * self.dug);
        u64::max(1, checks.ceil() as u64) * TICKS_PER_CHECK
    }
}

impl InCity for ServiceTunnels {
    fn read(&self, city: &City) -> usize {
        city.plants_with_tunnels()
    }
}

impl City {
    pub fn service_tunnels(&self) -> &ServiceTunnels {
        &self.features.service_tunnels
    }

    pub(super) fn do_keep_service_tunnels(&mut self, are_kept: bool) {
        self.features.service_tunnels.are_kept = are_kept;
    }

    /// Power stations and water plants.
    fn plants_with_tunnels(&self) -> usize {
        let all = self.utilities.list().iter();
        all.filter(|it| it.kind.can_break()).count()
    }

    /// What tunnels cost in a month.
    pub fn service_tunnels_price(&self) -> f64 {
        self.plants_with_tunnels() as f64 * PRICE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::breakdowns::{Health, Perils, REPAIR_TICKS};
    use crate::city::CityError;

    fn with(are_kept: bool, dug: f64) -> ServiceTunnels {
        ServiceTunnels { are_kept, dug }
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn they_are_dug_little_by_little_and_fall_in_if_nobody_cares() {
        let mut it = with(true, 0.0);
        assert_eq!(it.pass_month(3), 3.0 * PRICE);
        assert!((it.dug() - GAIN).abs() < 1e-12);
        for _ in 0..20 {
            it.pass_month(3);
        }
        assert_eq!(it.dug(), 1.0);
        it.are_kept = false;
        assert_eq!(it.pass_month(3), 0.0);
        assert!((it.dug() - (1.0 - LOSS)).abs() < 1e-12);
        for _ in 0..30 {
            it.pass_month(3);
        }
        assert_eq!(it, ServiceTunnels::default());
    }

    #[test]
    fn crews_need_up_to_half_the_time() {
        assert_eq!(with(false, 0.0).repair_ticks(REPAIR_TICKS), REPAIR_TICKS);
        assert_eq!(with(true, 1.0).repair_ticks(REPAIR_TICKS), REPAIR_TICKS / 2);
        for dug in [0.0, 0.1, 0.35, 0.99, 1.0] {
            let ticks = with(true, dug).repair_ticks(REPAIR_TICKS);
            assert!(ticks.is_multiple_of(TICKS_PER_CHECK));
            assert!((REPAIR_TICKS / 2..=REPAIR_TICKS).contains(&ticks));
        }
        // What breaks is ready sooner.
        let ready = |tunnels: ServiceTunnels| {
            let mut health = Health {
                condition: 20.0,
                repaired_tick: None,
            };
            let perils = Perils {
                repair_ticks: tunnels.repair_ticks(REPAIR_TICKS),
                ..Perils::USUAL
            };
            health.check(100, 1.0, 0.0, 0.0, perils);
            health.repaired_tick
        };
        assert_eq!(ready(ServiceTunnels::default()), Some(100 + REPAIR_TICKS));
        assert_eq!(ready(with(true, 1.0)), Some(100 + REPAIR_TICKS / 2));
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"serviceTunnels\""));
        city.keep_service_tunnels(true);
        assert!(city.service_tunnels_price() > 0.0);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["serviceTunnels"]["dug"] = serde_json::json!(1.5);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("service_tunnels")));
    }
}
