//! Heat for buildings when it is cold outside. Plants send it through pipes along the streets,
//! and whoever gets none heats with electricity.

use std::collections::{BTreeMap, BTreeSet};

use prism_domain::heating::{SavedCold, SavedHeatPlant, SavedHeating};
use prism_world::drainage::Grid;
use prism_world::js_math::round;
use prism_world::world::World;

use crate::lines::{Feed, Lines, Load, carry};
use crate::road_groups::RoadGroups;
use crate::roads::{RoadKind, Roads};
use crate::utilities::Consumer;
use crate::zones::Zones;

pub const LABEL: &str = "Heating plant";
pub const CONSTRUCTION_COST: f64 = 14_000.0;
/// What a plant sends at most, in units of power that heaters would need for it.
pub const CAPACITY: f64 = 240.0;
/// What a plant costs each month, and the gas for each unit.
pub const OPERATING_COST: f64 = 60.0;
const FUEL: f64 = 0.4;

/// Nobody heats if it is warmer than that outside.
const BALANCE_POINT_C: f64 = 15.0;
/// What a building of usual walls needs for each degree, of the power that it uses anyway.
const SHARE_PER_DEGREE: f64 = 0.03;
const LARGEST_SHARE: f64 = 0.6;
/// How much heat gets through new walls, and what each year adds up to `OLD`.
const NEW_WALLS: f64 = 0.7;
const OLD: f64 = 50.0;
const OLD_WALLS: f64 = 1.3;

/// How much the coldest building harms, of what the worst air does.
const HARM: f64 = 0.8;

/// A saved plant where none can be, or a building that cannot be so cold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidHeating;

/// What heating pipes along a street carry at most.
const fn capacity(kind: RoadKind) -> f64 {
    match kind {
        RoadKind::Local => 120.0,
        RoadKind::Collector => 300.0,
        RoadKind::Arterial => 800.0,
    }
}

/// How much heat walls let through, by the years since a building was new or renovated.
/// It is 1 for a building of 25 years.
pub fn leaks(age: f64) -> f64 {
    NEW_WALLS + (OLD_WALLS - NEW_WALLS) * (age / OLD).clamp(0.0, 1.0)
}

/// The heat that a building needs that uses so much power without it.
pub fn demand(power: f64, celsius: f64, age: f64) -> f64 {
    let degrees = f64::max(0.0, BALANCE_POINT_C - celsius);
    let share = f64::min(LARGEST_SHARE, degrees * SHARE_PER_DEGREE * leaks(age));
    round(power * share * 100.0) / 100.0
}

/// What plants did in one pass.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeatPass {
    pub demand: f64,
    /// What arrives.
    pub served: f64,
    /// With what gets lost on the way.
    pub sent: f64,
    /// The share of its heat that each building gets, row by row. Only of those that need some.
    pub shares: BTreeMap<usize, f64>,
    /// How full the pipes are, from 0 to 1, by cell. Only where something flows.
    pub pipes: Vec<(usize, f64)>,
}

/// Plants, and how cold buildings are from 0 to 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heating {
    plants: BTreeSet<usize>,
    cold: BTreeMap<usize, f64>,
}

impl Heating {
    /// `is_taken` tells where something else stands.
    pub(crate) fn load(
        saved: Option<SavedHeating>,
        world: &World,
        roads: &Roads,
        zones: &Zones,
        is_taken: impl Fn(usize) -> bool,
    ) -> Result<Self, InvalidHeating> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let mut heating = Self::default();
        for it in &saved.plants {
            let cell = world
                .buildable_cell(it.x, it.y)
                .filter(|&cell| roads.cells()[cell].is_none() && zones.cells()[cell].is_none())
                .filter(|&cell| !is_taken(cell))
                .ok_or(InvalidHeating)?;
            if !heating.plants.insert(cell) {
                return Err(InvalidHeating);
            }
        }
        let grid = world.terrain().grid;
        for it in &saved.cold {
            let is_valid =
                it.x < grid.width && it.y < grid.height && it.cold > 0.0 && it.cold <= 1.0;
            let cell = it.y * grid.width + it.x;
            if !is_valid || heating.cold.insert(cell, it.cold).is_some() {
                return Err(InvalidHeating);
            }
        }
        if heating == Self::default() {
            return Err(InvalidHeating);
        }
        Ok(heating)
    }

    /// `None` if there is nothing to keep.
    pub(crate) fn saved(&self, grid: Grid) -> Option<SavedHeating> {
        let place = |cell: usize| (cell % grid.width, cell / grid.width);
        (*self != Self::default()).then(|| SavedHeating {
            plants: (self.plants())
                .map(|cell| SavedHeatPlant {
                    x: place(cell).0 as f64,
                    y: place(cell).1 as f64,
                })
                .collect(),
            cold: (self.cold.iter())
                .map(|(&cell, &cold)| SavedCold {
                    x: place(cell).0,
                    y: place(cell).1,
                    cold,
                })
                .collect(),
        })
    }

    pub fn is_at(&self, cell: usize) -> bool {
        self.plants.contains(&cell)
    }

    /// The cells of all plants, in order.
    pub fn plants(&self) -> impl Iterator<Item = usize> {
        self.plants.iter().copied()
    }

    /// How cold a building is, from 0 to 1.
    pub fn cold(&self, cell: usize) -> f64 {
        self.cold.get(&cell).copied().unwrap_or(0.0)
    }

    /// How much the cold harms those who live there, from 0 to 1, as bad air does.
    pub fn harm(&self, cell: usize) -> f64 {
        HARM * self.cold(cell)
    }

    /// Whether the cell is free is for the caller to check.
    pub(crate) fn build(&mut self, cell: usize) {
        self.plants.insert(cell);
    }

    pub(crate) fn remove(&mut self, cell: usize) -> bool {
        self.plants.remove(&cell)
    }

    /// Finds out who gets heat from plants. A city that does not pay all its bills has gas
    /// for less.
    pub(crate) fn send(
        &self,
        (roads, groups): (&Roads, &RoadGroups),
        consumers: &[Consumer],
        paid_share: f64,
    ) -> HeatPass {
        let demand = consumers.iter().fold(0.0, |sum, it| sum + it.heat_demand);
        let feeds: Vec<_> = self
            .plants()
            .filter_map(|cell| {
                Some(Feed {
                    cell,
                    group: *groups.beside(cell).first()?,
                    units: CAPACITY * paid_share.clamp(0.0, 1.0),
                })
            })
            .collect();
        let loads: Vec<_> = consumers
            .iter()
            .map(|consumer| Load {
                cell: consumer.cell,
                group: groups.beside(consumer.cell).first().copied(),
                units: consumer.heat_demand,
                rank: consumer.user.rank(),
            })
            .collect();
        let pipes = Lines {
            roads,
            groups,
            capacity,
        };
        let carried = carry(pipes, &feeds, &loads);
        let needs = loads.iter().zip(&carried.shares);
        let needs = needs.filter(|(load, _)| load.units > 0.0);
        let served = needs
            .clone()
            .fold(0.0, |sum, (load, share)| sum + load.units * share);
        HeatPass {
            demand,
            served,
            sent: carried.lost.iter().fold(served, |sum, lost| sum + lost),
            shares: needs.map(|(load, &share)| (load.cell, share)).collect(),
            pipes: carried.used,
        }
    }

    /// Keeps how cold buildings are: those that get too little from plants and too little
    /// power for heaters, by how much heat they need.
    pub(crate) fn feel(
        &mut self,
        consumers: &[Consumer],
        pass: &HeatPass,
        power: impl Fn(usize) -> f64,
    ) {
        let cold = consumers.iter().filter(|it| it.heat_demand > 0.0);
        let cold = cold.map(|it| {
            let share = pass.shares.get(&it.cell).copied().unwrap_or(0.0);
            let need = it.heat_demand / (it.user.power_demand() * LARGEST_SHARE);
            let missing = (1.0 - share) * (1.0 - power(it.cell));
            (it.cell, (need * missing).clamp(0.0, 1.0))
        });
        // What is left of rounding is not cold.
        self.cold = cold.filter(|it| it.1 > 0.001).collect();
    }

    /// What plants cost in a month in which they send that much.
    pub fn operating_cost(&self, sent: f64) -> f64 {
        self.plants.len() as f64 * OPERATING_COST + sent * FUEL
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building_types::DEFINITIONS;
    use crate::utilities::User;

    #[test]
    fn heating_demand_follows_season_and_insulation() {
        let need = |celsius, age| demand(100.0, celsius, age);
        assert_eq!(need(15.0, 50.0), 0.0);
        assert_eq!(need(30.0, 50.0), 0.0);
        assert_eq!(need(5.0, 25.0), 30.0);
        assert!(need(0.0, 25.0) > need(5.0, 25.0));
        assert_eq!(need(5.0, 0.0), 21.0);
        assert_eq!(need(5.0, 50.0), 39.0);
        assert_eq!(need(5.0, 500.0), 39.0);
        assert_eq!(need(-40.0, 50.0), 60.0);
    }

    /// Homes along a street of 12 cells that need 20 units each, with a plant at its west end.
    fn along(kind: RoadKind, plants: &[usize]) -> (HeatPass, Heating, Vec<Consumer>) {
        let grid = Grid {
            width: 12,
            height: 3,
        };
        let cells = (0..grid.len()).map(|cell| (cell / 12 == 1).then_some(kind));
        let roads = Roads::from_cells(cells.collect());
        let groups = RoadGroups::build(&roads, grid);
        let mut heating = Heating::default();
        for &cell in plants {
            heating.build(cell);
        }
        let homes = (2..12).map(|cell| Consumer {
            cell,
            user: User::Building(&DEFINITIONS[2]),
            power_demand: 38.0,
            heat_demand: 20.0,
            water_demand: 0,
        });
        let homes: Vec<_> = homes.collect();
        (heating.send((&roads, &groups), &homes, 1.0), heating, homes)
    }

    #[test]
    fn plants_heat_as_many_as_they_can_and_pipes_have_room_for() {
        assert_eq!(along(RoadKind::Local, &[]).0.served, 0.0);
        let near = |served: f64, wanted: f64| assert!((served - wanted).abs() < 0.2, "{served}");
        let (one, ..) = along(RoadKind::Local, &[24]);
        near(one.served, 120.0);
        assert!(one.sent > one.served);
        near(along(RoadKind::Local, &[0, 24]).0.served, 120.0);
        near(along(RoadKind::Collector, &[0, 24]).0.served, 200.0);
    }

    #[test]
    fn only_who_has_no_heat_and_no_power_is_cold() {
        let (pass, mut heating, homes) = along(RoadKind::Local, &[24]);
        heating.feel(&homes, &pass, |_| 1.0);
        assert!(homes.iter().all(|it| heating.cold(it.cell) == 0.0));
        heating.feel(&homes, &pass, |_| 0.0);
        let cold = homes
            .iter()
            .filter(|it| heating.cold(it.cell) > 0.5)
            .count();
        assert!((3..=4).contains(&cold), "{cold}");
        assert!(homes.iter().any(|it| heating.cold(it.cell) == 0.0));
    }
}
