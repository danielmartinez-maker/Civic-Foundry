//! Waste before the city has a service that collects it, from `GarbageSystem.ts`.
//! Landfills then take what comes over the roads by itself.

use std::collections::BTreeMap;

use prism_domain::compat::city_save::WasteBalance;
use prism_world::drainage::Grid;

use crate::lots::{lot_cell, lot_id};
use crate::road_groups::RoadGroups;
use crate::service_demand::Site;

const LANDFILL_CAPACITY: f64 = 90.0;

/// Waste at something that is not a building's place, twice at one, or less than none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidWaste;

/// What waits at each building. Amounts are whole numbers in every city that the game
/// made, so the order of the sums makes no difference.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OldWaste {
    waiting: BTreeMap<usize, f64>,
}

impl OldWaste {
    pub fn load(saved: &[(String, f64)], grid: &Grid) -> Result<Self, InvalidWaste> {
        let mut waiting = BTreeMap::new();
        for (building, amount) in saved {
            let lot = building.strip_prefix("building:").ok_or(InvalidWaste)?;
            let cell = lot_cell(lot, grid).ok_or(InvalidWaste)?;
            let is_amount = amount.is_finite() && *amount >= 0.0;
            if !is_amount || waiting.insert(cell, *amount).is_some() {
                return Err(InvalidWaste);
            }
        }
        Ok(Self { waiting })
    }

    /// What waits at a building.
    pub fn at(&self, cell: usize) -> f64 {
        self.waiting.get(&cell).copied().unwrap_or(0.0)
    }

    /// In the order of the names.
    pub fn saved(&self, map_width: usize) -> Vec<(String, f64)> {
        let name = |cell| format!("building:{}", lot_id(cell, map_width));
        let mut saved: Vec<_> = self.waiting.iter().map(|(&c, &n)| (name(c), n)).collect();
        saved.sort_by(|a, b| a.0.cmp(&b.0));
        saved
    }

    /// Adds the waste of a round, and takes it to the landfills. `sites` are in the
    /// order of their names.
    pub fn run(
        &mut self,
        sites: &[Site],
        landfills: impl Iterator<Item = usize>,
        groups: &RoadGroups,
    ) -> WasteBalance {
        let first_group = |cell| groups.beside(cell).first().copied();
        let mut waiting: BTreeMap<_, _> = sites
            .iter()
            .map(|site| (site.cell, self.waiting.get(&site.cell).copied()))
            .map(|(cell, amount)| (cell, amount.unwrap_or(0.0)))
            .collect();
        let before = sum(waiting.values());
        let mut generated = 0.0;
        for site in sites {
            let amount = site.definition.garbage_generation;
            generated += amount;
            *waiting.entry(site.cell).or_insert(0.0) += amount;
        }

        let mut capacity = vec![0.0; groups.count()];
        for group in landfills.filter_map(first_group) {
            capacity[group] += LANDFILL_CAPACITY;
        }
        let mut processed = 0.0;
        for site in sites {
            let Some(group) = first_group(site.cell) else {
                continue;
            };
            if let Some(waste) = waiting.get_mut(&site.cell) {
                let amount = f64::min(*waste, capacity[group]);
                *waste -= amount;
                capacity[group] -= amount;
                processed += amount;
            }
        }
        self.waiting = waiting;
        let workload = before + generated;
        WasteBalance {
            generated,
            processed,
            backlog: sum(self.waiting.values()),
            service_ratio: if workload == 0.0 {
                1.0
            } else {
                f64::min(1.0, processed / f64::max(1.0, workload))
            },
        }
    }
}

/// The same balance once a service collects waste. `processed` counts from the
/// beginning of the city.
pub fn balance(generated: f64, processed: f64, backlog: f64) -> WasteBalance {
    let workload = generated + backlog;
    WasteBalance {
        generated,
        processed,
        backlog,
        service_ratio: if workload <= 0.0 {
            1.0
        } else {
            f64::min(1.0, generated / workload)
        },
    }
}

fn sum<'a>(amounts: impl Iterator<Item = &'a f64>) -> f64 {
    amounts.fold(0.0, |sum, amount| sum + amount)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_the_work_done_is_half_a_service() {
        assert_eq!(balance(4.0, 100.0, 4.0).service_ratio, 0.5);
        assert_eq!(balance(4.0, 100.0, 0.0).service_ratio, 1.0);
        assert_eq!(balance(0.0, 100.0, 0.0).service_ratio, 1.0);
    }

    #[test]
    fn waste_belongs_to_buildings() {
        let grid = Grid {
            width: 4,
            height: 4,
        };
        let load = |name: &str, amount| OldWaste::load(&[(name.into(), amount)], &grid);
        let one = load("building:lot:1,2", 3.0).unwrap();
        assert_eq!(one.saved(4), [("building:lot:1,2".into(), 3.0)]);
        assert_eq!(load("building:lot:4,2", 3.0), Err(InvalidWaste));
        assert_eq!(load("building:lot:1,2", -3.0), Err(InvalidWaste));
    }
}
