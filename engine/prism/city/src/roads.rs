//! Road cells.
//!
//! These are the rules of roads alone. `City` checks whether something is in the way or
//! needs the road.

use prism_domain::compat::city_save::{SavedRoadKind, SavedRoads};
use prism_domain::js_math::round;
use prism_world::world::World;

use crate::numbers::{Numbers, RoadNumbers};
use crate::treasury::{RoadDebitRefusal, Treasury};

/// How many times as much as on easy ground a road costs where it crosses water.
const BRIDGE_PRICE: f64 = 10.0;
/// How many travelers fit on a cell, of those whom it lets through in a minute.
const ROOM_SHARE: f64 = 0.25;

/// Codes are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum RoadKind {
    Local = 1,
    Collector = 2,
    Arterial = 3,
}

impl RoadKind {
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::Local),
            2 => Some(Self::Collector),
            3 => Some(Self::Arterial),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Collector => "collector",
            Self::Arterial => "arterial",
        }
    }

    fn numbers(self) -> &'static RoadNumbers {
        &Numbers::get().roads[self as usize - 1]
    }

    /// The speed on an empty road.
    pub fn cells_per_second(self) -> f64 {
        self.numbers().cells_per_second
    }

    /// Going one way.
    pub fn lanes(self) -> u32 {
        self.numbers().lanes
    }

    /// Travelers that one lane lets through in a minute.
    pub fn lane_capacity(self) -> f64 {
        self.numbers().lane_capacity
    }

    /// Travelers that all lanes going one way let through in a minute.
    pub fn capacity(self) -> f64 {
        f64::from(self.lanes()) * self.lane_capacity()
    }

    /// Travelers in vehicles who fit on a cell, going one way.
    pub fn room(self) -> f64 {
        self.capacity() * ROOM_SHARE
    }

    fn cost_per_cell(self) -> f64 {
        self.numbers().cost_per_cell
    }
}

impl From<RoadKind> for SavedRoadKind {
    fn from(kind: RoadKind) -> Self {
        match kind {
            RoadKind::Local => Self::Local,
            RoadKind::Collector => Self::Collector,
            RoadKind::Arterial => Self::Arterial,
        }
    }
}

impl From<SavedRoadKind> for RoadKind {
    fn from(saved: SavedRoadKind) -> Self {
        match saved {
            SavedRoadKind::Local => Self::Local,
            SavedRoadKind::Collector => Self::Collector,
            SavedRoadKind::Arterial => Self::Arterial,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoadRefusal {
    EmptyPath,
    RepeatedCell,
    Unbuildable,
    AlreadyThere,
    InsufficientFunds { cost: f64 },
    AppropriationExceeded { cost: f64 },
}

/// A saved road where nothing can be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MisplacedRoad;

#[derive(Clone, Debug, PartialEq)]
pub struct Roads {
    /// One per map cell.
    cells: Vec<Option<RoadKind>>,
    /// Number of changes so far.
    revision: u64,
}

impl Roads {
    /// If the save lists a cell twice, the later one counts.
    pub fn load(saved: &SavedRoads, world: &World) -> Result<Self, MisplacedRoad> {
        let mut cells = vec![None; world.terrain().grid.len()];
        for road in &saved.cells {
            let cell = open_cell(world, road.x, road.y).ok_or(MisplacedRoad)?;
            cells[cell] = Some(road.kind.into());
        }
        Ok(Self {
            cells,
            revision: saved.revision,
        })
    }

    #[cfg(test)]
    pub(crate) fn from_cells(cells: Vec<Option<RoadKind>>) -> Self {
        Self { cells, revision: 0 }
    }

    #[cfg(test)]
    pub(crate) fn changed_to(&self, cells: Vec<Option<RoadKind>>) -> Self {
        let revision = self.revision + 1;
        Self { cells, revision }
    }

    /// Pays for and builds the cells of a path that have no road yet. Roads
    /// already on it keep their kind. Returns the cost.
    pub fn place(
        &mut self,
        path: &[(f64, f64)],
        kind: RoadKind,
        world: &World,
        treasury: &mut Treasury,
        tick: u64,
    ) -> Result<f64, RoadRefusal> {
        if path.is_empty() {
            return Err(RoadRefusal::EmptyPath);
        }
        let mut on_path = vec![false; self.cells.len()];
        let mut added = Vec::new();
        for &(x, y) in path {
            // Off the map nothing can be built, so only cells can repeat.
            let cell = open_cell(world, x, y).ok_or(RoadRefusal::Unbuildable)?;
            if std::mem::replace(&mut on_path[cell], true) {
                return Err(RoadRefusal::RepeatedCell);
            }
            if self.cells[cell].is_none() {
                added.push(cell);
            }
        }
        if added.is_empty() {
            return Err(RoadRefusal::AlreadyThere);
        }
        let cost = round_currency(added.iter().fold(0.0, |cost, &cell| {
            let difficulty = if world.is_water(cell) {
                BRIDGE_PRICE
            } else {
                world.preparation_multiplier_at(cell)
            };
            cost + kind.cost_per_cell() * difficulty
        }));
        treasury
            .try_road_debit(tick, cost, format!("Build {} road", kind.name()))
            .map_err(|why| match why {
                RoadDebitRefusal::Cash => RoadRefusal::InsufficientFunds { cost },
                RoadDebitRefusal::Appropriation => RoadRefusal::AppropriationExceeded { cost },
            })?;
        for cell in added {
            self.cells[cell] = Some(kind);
        }
        self.revision += 1;
        Ok(cost)
    }

    /// Takes away the road at a cell of the map, and says what it was.
    pub fn remove(&mut self, cell: usize) -> Option<RoadKind> {
        let removed = self.cells[cell].take();
        self.revision += u64::from(removed.is_some());
        removed
    }

    /// The road at each map cell, row by row.
    pub fn cells(&self) -> &[Option<RoadKind>] {
        &self.cells
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }
}

/// The cell at these coordinates, if it can have a road: where one can build, and on water,
/// where the road is a bridge.
fn open_cell(world: &World, x: f64, y: f64) -> Option<usize> {
    let on_water = || {
        let cell = world.terrain().grid.cell_at(x, y);
        cell.filter(|&cell| world.is_water(cell))
    };
    world.buildable_cell(x, y).or_else(on_water)
}

fn round_currency(value: f64) -> f64 {
    round((value + f64::EPSILON) * 100.0) / 100.0
}

#[cfg(test)]
mod tests {
    use prism_domain::compat::city_save::{SavedRoad, SavedTreasury};
    use prism_world::terrain::{SurfaceWater, Terrain};

    use super::*;

    #[test]
    fn road_appropriation_charges_a_bridge_once() {
        let (world, mut roads, mut treasury) = town(1000.0);
        treasury.set_road_appropriation(49, Some(40_000)).unwrap();
        let initial = treasury.clone();
        let route = [(0.0, 2.0), (1.0, 2.0)];
        assert_eq!(
            roads.place(&route, RoadKind::Local, &world, &mut treasury, 49),
            Err(RoadRefusal::AppropriationExceeded { cost: 440.0 })
        );
        assert_eq!(treasury, initial);
        assert_eq!(roads.revision(), 0);
        treasury.set_road_appropriation(49, Some(44_000)).unwrap();
        assert_eq!(
            roads.place(&route, RoadKind::Local, &world, &mut treasury, 49),
            Ok(440.0)
        );
        assert_eq!(treasury.balance(), 560.0);
        assert_eq!(treasury.postings().len(), 1);
        assert_eq!(treasury.postings()[0].amount, -440.0);
        assert_eq!(
            treasury.road_appropriation(49).unwrap().remaining_cents(),
            0
        );
        assert_eq!(treasury.set_road_appropriation(49, Some(44_000)), Ok(()));
        assert_eq!(
            treasury.road_appropriation(49).unwrap().remaining_cents(),
            0
        );
        assert!(treasury.set_road_appropriation(49, None).is_err());

        assert_eq!(roads.remove(8), Some(RoadKind::Local));
        assert_eq!(
            treasury.road_appropriation(49).unwrap().remaining_cents(),
            0
        );
        assert_eq!(
            treasury.road_appropriation(50).unwrap().remaining_cents(),
            44_000
        );
        assert_eq!(treasury.road_appropriation(50).unwrap().renews_at, 100);
        assert_eq!(
            roads.place(&route, RoadKind::Local, &world, &mut treasury, 50),
            Ok(40.0)
        );
        assert_eq!(
            treasury.road_appropriation(50).unwrap().remaining_cents(),
            40_000
        );
    }

    #[test]
    fn road_appropriation_ignores_unpaid_roads_and_maintenance() {
        let (world, mut roads, mut treasury) = town(40.0);
        treasury.set_road_appropriation(0, Some(10_000)).unwrap();
        assert_eq!(
            roads.place(
                &[(0.0, 0.0), (1.0, 0.0)],
                RoadKind::Local,
                &world,
                &mut treasury,
                0
            ),
            Err(RoadRefusal::InsufficientFunds { cost: 80.0 })
        );
        assert_eq!(treasury.road_appropriation(0).unwrap().spent_cents, 0);
        assert_eq!(roads.revision(), 0);
        assert!(treasury.postings().is_empty());
        assert_eq!(treasury.try_debit(3.0, "Road upkeep".into()), Ok(()));
        assert_eq!(treasury.road_appropriation(0).unwrap().spent_cents, 0);
        assert_eq!(treasury.set_road_appropriation(0, None), Ok(()));
        assert_eq!(treasury.road_appropriation(0), None);
    }

    /// Flat, easy ground with one cell in the corner that cannot be built on.
    fn town(balance: f64) -> (World, Roads, Treasury) {
        let mut terrain = Terrain::blank(4, 3, 30.0).unwrap();
        terrain.bearing_capacity.fill(100.0);
        terrain.preparation.fill(1.0);
        terrain.buildable.fill(1);
        terrain.buildable[11] = 0;
        // Water on the way from (0, 2) to (2, 2).
        terrain.buildable[9] = 0;
        terrain.surface_water[9] = SurfaceWater::River as u8;
        let world = World::from_terrain(terrain).unwrap();
        let roads = Roads::load(&SavedRoads::default(), &world).unwrap();
        let treasury = SavedTreasury {
            balance,
            transactions: Vec::new(),
            road_appropriation: None,
        };
        (world, roads, treasury.into())
    }

    #[test]
    fn only_new_cells_are_paid_for_and_changed() {
        let (world, mut roads, mut treasury) = town(1000.0);
        let mut place = |path: &[_], kind| roads.place(path, kind, &world, &mut treasury, 0);
        assert_eq!(place(&[(1.0, 1.0)], RoadKind::Arterial), Ok(100.0));
        let row = [(0.0, 1.0), (1.0, 1.0), (2.0, 1.0)];
        assert_eq!(place(&row, RoadKind::Local), Ok(80.0));
        assert_eq!(
            place(&row, RoadKind::Collector),
            Err(RoadRefusal::AlreadyThere)
        );

        assert_eq!(
            roads.cells()[4..8],
            [
                Some(RoadKind::Local),
                Some(RoadKind::Arterial),
                Some(RoadKind::Local),
                None
            ]
        );
        assert_eq!(treasury.balance(), 820.0);
        assert_eq!(treasury.postings()[1].reason, "Build local road");
        assert_eq!(roads.remove(5), Some(RoadKind::Arterial));
        assert_eq!(roads.remove(5), None);
        assert_eq!(roads.revision(), 3);
    }

    #[test]
    fn roads_cross_water_at_the_price_of_a_bridge() {
        let (world, mut roads, mut treasury) = town(1000.0);
        let path = [(0.0, 2.0), (1.0, 2.0), (2.0, 2.0)];
        let cost = roads.place(&path, RoadKind::Local, &world, &mut treasury, 0);
        assert_eq!(cost, Ok(480.0));
        assert_eq!(treasury.balance(), 520.0);
        let cell = |x: u32, y: u32| SavedRoad {
            x: x.into(),
            y: y.into(),
            kind: SavedRoadKind::Local,
        };
        let load = |cells| {
            let saved = SavedRoads { revision: 1, cells };
            Roads::load(&saved, &world)
        };
        let loaded = load(vec![cell(0, 2), cell(1, 2), cell(2, 2)]);
        assert_eq!(loaded.unwrap().cells(), roads.cells());
        // Still not on cliffs.
        assert_eq!(load(vec![cell(3, 2)]), Err(MisplacedRoad));
    }

    #[test]
    fn a_refused_road_changes_nothing() {
        let (world, mut roads, mut treasury) = town(79.99);
        let before = (roads.clone(), treasury.clone());
        let refused: [(&[_], _); 5] = [
            (&[], RoadRefusal::EmptyPath),
            (&[(0.0, 0.0), (0.0, 0.0)], RoadRefusal::RepeatedCell),
            (&[(0.0, 0.0), (3.0, 2.0)], RoadRefusal::Unbuildable),
            (&[(0.0, 0.0), (0.5, 0.0)], RoadRefusal::Unbuildable),
            (
                &[(0.0, 0.0), (1.0, 0.0)],
                RoadRefusal::InsufficientFunds { cost: 80.0 },
            ),
        ];
        for (path, refusal) in refused {
            let result = roads.place(path, RoadKind::Local, &world, &mut treasury, 0);
            assert_eq!(result, Err(refusal));
        }
        assert_eq!((roads, treasury), before);
    }
}
