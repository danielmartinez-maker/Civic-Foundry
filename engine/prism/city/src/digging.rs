//! What the ground between two stations makes of a tunnel, and what digging there costs.

use prism_world::terrain::{SurfaceWater, Terrain};

/// For a cell of soft and dry ground.
pub const PRICE: f64 = 400.0;
/// How deep trains drive, in meters. Rock above that is in the way.
const DEPTH: f64 = 6.0;
/// Water that is less deep than this runs into the tunnel, in meters.
const WET: f64 = 1.5;
/// What each adds to the price, as a share of it.
pub const ROCK: f64 = 0.5;
pub const GROUNDWATER: f64 = 0.25;
pub const UNDER_WATER: f64 = 1.5;

/// The cells of some tunnels, by what makes them hard to dig. Some count twice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ground {
    pub cells: usize,
    pub rock: usize,
    /// With water in the ground, but none above it.
    pub wet: usize,
    /// Below lakes, rivers and the sea.
    pub under_water: usize,
}

impl Ground {
    /// Adds a tunnel between the cells of two stations. It leads east or west first, and then
    /// north or south. The cell of the second station is not counted, as stations are dug
    /// when they are built.
    pub(crate) fn dig(&mut self, from: usize, to: usize, terrain: &Terrain) {
        let width = terrain.grid.width;
        let (corner, end) = (from / width * width + to % width, to);
        let along = |a: usize, b: usize, step: usize| {
            let count = a.abs_diff(b) / step;
            (0..count).map(move |it| if a < b { a + it * step } else { a - it * step })
        };
        for cell in along(from, corner, 1).chain(along(corner, end, width)) {
            self.cells += 1;
            self.rock += usize::from(terrain.bedrock_depth[cell] < DEPTH);
            if terrain.surface_water[cell] != SurfaceWater::None as u8 {
                self.under_water += 1;
            } else {
                self.wet += usize::from(terrain.groundwater_depth[cell] < WET);
            }
        }
    }

    pub fn cost(&self) -> f64 {
        let harder = ROCK * self.rock as f64
            + GROUNDWATER * self.wet as f64
            + UNDER_WATER * self.under_water as f64;
        PRICE * (self.cells as f64 + harder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Soft and dry everywhere, five cells wide.
    fn terrain() -> Terrain {
        let mut terrain = Terrain::blank(5, 4, 20.0).unwrap();
        terrain.bedrock_depth.fill(20.0);
        terrain.groundwater_depth.fill(10.0);
        terrain
    }

    fn ground(from: usize, to: usize, terrain: &Terrain) -> Ground {
        let mut ground = Ground::default();
        ground.dig(from, to, terrain);
        ground
    }

    #[test]
    fn soft_ground_costs_the_same_in_all_directions() {
        let terrain = terrain();
        for (from, to, cells) in [(0, 4, 4), (4, 0, 4), (0, 15, 3), (18, 1, 5), (6, 6, 0)] {
            let ground = ground(from, to, &terrain);
            assert_eq!(ground.cells, cells, "{from} to {to}");
            assert_eq!(ground.cost(), PRICE * cells as f64);
        }
    }

    #[test]
    fn rock_and_water_make_tunnels_dear() {
        let mut terrain = terrain();
        terrain.bedrock_depth[1] = DEPTH - 0.1;
        terrain.groundwater_depth[1] = WET - 0.1;
        terrain.groundwater_depth[2] = 0.0;
        terrain.surface_water[2] = SurfaceWater::River as u8;
        // Not on the way.
        terrain.surface_water[7] = SurfaceWater::Lake as u8;
        let ground = ground(0, 4, &terrain);
        let expected = Ground {
            cells: 4,
            rock: 1,
            wet: 1,
            under_water: 1,
        };
        assert_eq!(ground, expected);
        let share = 4.0 + ROCK + GROUNDWATER + UNDER_WATER;
        assert_eq!(ground.cost(), PRICE * share);
    }

    #[test]
    fn tunnels_turn_where_they_should() {
        let mut terrain = terrain();
        // East first, and then south.
        terrain.surface_water[4] = SurfaceWater::Lake as u8;
        assert_eq!(ground(0, 19, &terrain).under_water, 1);
        terrain.surface_water[4] = SurfaceWater::None as u8;
        terrain.surface_water[15] = SurfaceWater::Lake as u8;
        assert_eq!(ground(0, 19, &terrain).under_water, 0);
    }
}
