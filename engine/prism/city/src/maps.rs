//! Maps that ship with the game.
//!
//! Each is made by rules from a fixed seed. Only arithmetic and square roots are used, which
//! give the same bits on all machines.

use prism_domain::world::raster::TerrainRaster;
use prism_domain::world::types::SurfaceWaterClass;

const WIDTH: usize = 120;
const HEIGHT: usize = 72;
const METERS_PER_CELL: f64 = 30.0;
const VALLEY_SEED: u32 = 7_305;
/// The valley floor at the western edge, in meters.
const FLOOR: f64 = 412.0;
/// How much lower each column of the river is than the one to the west.
const FALL: f64 = 0.15;
/// How far the flat floor reaches from the river, in cells.
const FLOOR_REACH: f64 = 15.0;
const RIVER_REACH: f64 = 1.1;
const RIVER_DEPTH: f64 = 2.5;
/// The column of the road into the valley, which has the first bridge over the river.
pub const VALLEY_ROAD: usize = 45;
/// Where that road ends, north of the river.
pub const VALLEY_ROAD_END: usize = 34;
const EROSION_ROUNDS: usize = 24;

/// Smooth, from 0 to 1.
fn noise(x: f64, y: f64, seed: u32) -> f64 {
    let (column, row) = (x.floor(), y.floor());
    let ease = |it: f64| it * it * (3.0 - 2.0 * it);
    let (dx, dy) = (ease(x - column), ease(y - row));
    let corner = |a: i32, b: i32| {
        let (a, b) = ((column as i32 + a) as u32, (row as i32 + b) as u32);
        let mut hash = a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca77) ^ seed;
        hash = (hash ^ (hash >> 15)).wrapping_mul(0x2c1b_3c6d);
        hash = (hash ^ (hash >> 12)).wrapping_mul(0x297a_2d39);
        f64::from(hash ^ (hash >> 15)) / f64::from(u32::MAX)
    };
    let above = corner(0, 0) * (1.0 - dx) + corner(1, 0) * dx;
    let below = corner(0, 1) * (1.0 - dx) + corner(1, 1) * dx;
    above * (1.0 - dy) + below * dy
}

/// Several sizes of noise on top of each other, from 0 to 1.
fn rough(x: f64, y: f64, seed: u32) -> f64 {
    let sizes = [(1.0, 0.5), (2.03, 0.27), (4.1, 0.15), (8.3, 0.08)];
    let sizes = sizes.into_iter().zip(seed..);
    sizes
        .map(|((by, share), seed)| noise(x * by, y * by, seed) * share)
        .sum()
}

/// Sharp crests, from 0 to 1.
fn crests(x: f64, y: f64, seed: u32) -> f64 {
    let crest = |by: f64, seed| 1.0 - (noise(x * by, y * by, seed) * 2.0 - 1.0).abs();
    let (large, small) = (crest(1.0, seed), crest(2.1, seed + 1));
    large * large * 0.7 + small * small * 0.3
}

fn smooth(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Lets rain cut valleys: more where more water comes together, and where it is steep.
fn erode(heights: &mut [f64], strength: impl Fn(usize) -> f64) {
    let mut order: Vec<usize> = (0..heights.len()).collect();
    for _ in 0..EROSION_ROUNDS {
        order.sort_by(|&a, &b| heights[b].total_cmp(&heights[a]).then(a.cmp(&b)));
        let mut water = vec![1.0_f64; heights.len()];
        let before = heights.to_vec();
        for &cell in &order {
            let (x, y) = (cell % WIDTH, cell / WIDTH);
            let mut steepest = (0.0, cell);
            for (dx, dy) in [
                (0, -1),
                (1, 0),
                (0, 1),
                (-1, 0),
                (1, -1),
                (1, 1),
                (-1, 1),
                (-1, -1),
            ] {
                let (Some(x), Some(y)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                else {
                    continue;
                };
                if x >= WIDTH || y >= HEIGHT {
                    continue;
                }
                let beside = y * WIDTH + x;
                let way = if dx == 0 || dy == 0 {
                    1.0
                } else {
                    std::f64::consts::SQRT_2
                };
                let slope = (before[cell] - before[beside]) / way;
                if slope > steepest.0 {
                    steepest = (slope, beside);
                }
            }
            let (slope, to) = steepest;
            if to != cell {
                water[to] += water[cell];
                let cut = strength(cell) * water[cell].sqrt() * slope;
                heights[cell] -= cut.min(slope * 0.4);
            }
        }
        // Loose earth slides down a little.
        let cut = heights.to_vec();
        for y in 1..HEIGHT - 1 {
            for x in 1..WIDTH - 1 {
                let cell = y * WIDTH + x;
                let around = cut[cell - 1] + cut[cell + 1] + cut[cell - WIDTH] + cut[cell + WIDTH];
                heights[cell] += (around / 4.0 - cut[cell]) * 0.06;
            }
        }
    }
}

/// A river in a flat valley between foothills in the south and a ridge in the north.
pub fn mountain_valley() -> TerrainRaster {
    let seed = VALLEY_SEED;
    let river: Vec<f64> = (0..WIDTH)
        .map(|x| {
            43.0 + (noise(x as f64 / 15.0, 0.5, seed) - 0.5) * 25.0
                + (noise(x as f64 / 6.0, 0.5, seed + 1) - 0.5) * 5.0
        })
        .collect();
    let floor_at = |x: usize| FLOOR - x as f64 * FALL;
    // Across the flow, not straight up, so that it is as wide where it bends.
    let to_river = |x: usize, y: usize| {
        let near = x.saturating_sub(12)..(x + 13).min(WIDTH);
        let away = near.map(|at| {
            let (dx, dy) = (at as f64 - x as f64, river[at] - y as f64);
            (dx * dx + dy * dy).sqrt()
        });
        away.fold(f64::INFINITY, f64::min)
    };
    let cells = || (0..WIDTH * HEIGHT).map(|cell| (cell % WIDTH, cell / WIDTH));
    let away: Vec<f64> = cells().map(|(x, y)| to_river(x, y)).collect();
    let mut elevation: Vec<f64> = cells()
        .zip(&away)
        .map(|((x, y), &away)| {
            let (h, v) = (x as f64, y as f64);
            let reach = FLOOR_REACH + (rough(h / 17.0, v / 17.0, seed + 10) - 0.5) * 16.0;
            let beyond = (away - reach).max(0.0);
            let rise = if v < river[x] {
                let share = beyond / 23.0;
                // Bent, so that spurs and side valleys do not run side by side.
                let bend = |at: f64, seed| (rough(h / 13.0 + at, v / 13.0, seed) - 0.5) * 17.0;
                let (a, b) = (h + bend(0.0, seed + 50), v + bend(7.7, seed + 60));
                let peaks = 0.3 + 0.8 * crests(a / 21.0, b / 21.0, seed + 20);
                let foot = smooth(share * 1.6) * 90.0;
                foot + 690.0 * share.min(1.15) * smooth(share * 1.2 + 0.1) * peaks
            } else {
                let hills = rough(h / 15.0, v / 15.0, seed + 30);
                smooth(beyond / 16.0) * (35.0 + 150.0 * hills)
            };
            floor_at(x) + away * 0.12 + (rough(h / 9.0, v / 9.0, seed + 40) - 0.5) * 3.0 + rise
        })
        .collect();
    erode(&mut elevation, |cell| {
        if away[cell] < FLOOR_REACH - 4.0 {
            0.0
        } else {
            0.02
        }
    });

    let mut water = vec![SurfaceWaterClass::None; WIDTH * HEIGHT];
    for (cell, &away) in away.iter().enumerate() {
        if away <= RIVER_REACH {
            water[cell] = SurfaceWaterClass::River;
            elevation[cell] = floor_at(cell % WIDTH) - RIVER_DEPTH;
        } else {
            // Rain leaves no hollows below the river beside it.
            elevation[cell] = elevation[cell].max(floor_at(cell % WIDTH) + 0.5);
        }
        elevation[cell] = (elevation[cell] * 1000.0).round() / 1000.0;
    }
    TerrainRaster {
        seed,
        width: WIDTH,
        height: HEIGHT,
        meters_per_cell: METERS_PER_CELL,
        elevation,
        water,
    }
}

#[cfg(test)]
mod tests {
    use prism_world::world::World;

    use super::*;
    use crate::city::City;
    use crate::roads::RoadKind;
    use crate::utilities::UtilityKind;
    use crate::zones::ZoneKind;

    fn found() -> City {
        City::mountain_valley().ok().unwrap()
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// Cities keep their own land, but everyone must begin on the same.
    #[test]
    fn the_valley_is_the_same_on_every_machine() {
        let bytes = |map: &TerrainRaster| -> Vec<u8> {
            let heights = map
                .elevation
                .iter()
                .flat_map(|it| it.to_bits().to_le_bytes());
            let water = map.water.iter().map(|&it| it as u8);
            heights.chain(water).collect()
        };
        let map = mountain_valley();
        let mark = bytes(&map)
            .iter()
            .fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            });
        assert_eq!(format!("{mark:016x}"), "628af8546e43dee4");
    }

    #[test]
    fn the_valley_has_room_for_a_city_below_a_high_ridge() {
        let map = mountain_valley();
        let world = World::import(&map).unwrap();
        let land = world.terrain();
        let cells = map.elevation.len();
        let share = |is: &dyn Fn(usize) -> bool| {
            (0..cells).filter(|&it| is(it)).count() as f64 / cells as f64
        };
        let gentle = share(&|it| land.buildable[it] != 0 && land.slope[it] < 0.1);
        assert!(gentle >= 0.45, "{gentle}");
        let cliffs = share(&|it| land.slope[it] > 0.6);
        assert!(cliffs > 0.1, "{cliffs}");
        let peak = map.elevation.iter().copied().fold(0.0, f64::max);
        assert!((600.0..=850.0).contains(&(peak - FLOOR)), "{peak}");
    }

    #[test]
    fn the_river_runs_down_through_the_whole_valley() {
        let map = mountain_valley();
        let level = |x: usize| {
            let column = (0..HEIGHT).map(|y| y * WIDTH + x);
            let wet = column.filter(|&it| map.water[it] == SurfaceWaterClass::River);
            wet.map(|it| map.elevation[it]).reduce(f64::max)
        };
        let mut before = f64::INFINITY;
        for x in 0..WIDTH {
            let level = level(x).unwrap_or_else(|| panic!("no river in column {x}"));
            assert!(level < before, "the river rises in column {x}");
            before = level;
        }
    }

    #[test]
    fn a_city_in_the_valley_begins_with_a_road_and_all_its_money() {
        let city = found();
        assert_eq!(city.treasury.balance(), 250_000.0);
        assert_eq!(city.population(), 0.0);
        assert_eq!(city.speed(), 0.0);
        for y in VALLEY_ROAD_END..HEIGHT {
            let kind = city.roads().cells()[y * WIDTH + VALLEY_ROAD];
            assert_eq!(kind, Some(RoadKind::Arterial), "at {y}");
        }
        let water = &city.world.terrain().surface_water;
        let wet = |y: &usize| water[y * WIDTH + VALLEY_ROAD] != 0;
        let bridge: Vec<_> = (VALLEY_ROAD_END..HEIGHT).filter(wet).collect();
        assert!((2..=4).contains(&bridge.len()), "{bridge:?}");
        assert!(bridge[0] > VALLEY_ROAD_END + 1);
    }

    /// The road must be of use on both sides of the river.
    #[test]
    fn people_move_to_both_banks_and_a_saved_valley_goes_on_the_same() {
        let mut city = found();
        let (x, north, south) = (VALLEY_ROAD as f64, VALLEY_ROAD_END as f64, HEIGHT as f64);
        for (kind, side) in [(UtilityKind::Power, 1.0), (UtilityKind::Water, -1.0)] {
            city.place_utility(kind, x + side, north).unwrap();
        }
        let homes = |from: f64| -> Vec<_> {
            (1..=6)
                .flat_map(|y| {
                    [
                        (x - 1.0, from + f64::from(y)),
                        (x + 1.0, from + f64::from(y)),
                    ]
                })
                .collect()
        };
        for from in [north, south - 12.0] {
            assert_eq!(
                city.paint_zone(&homes(from), ZoneKind::Residential)
                    .unwrap(),
                12
            );
        }
        for _ in 0..600 {
            city.step().unwrap();
        }
        let is_lived_in = |from: f64| {
            let built = |&(x, y): &(f64, f64)| {
                city.buildings()
                    .on_lots()
                    .contains_key(&(y as usize * WIDTH + x as usize))
            };
            homes(from).iter().any(built)
        };
        assert!(is_lived_in(north) && is_lived_in(south - 12.0));
        assert!(city.population() > 0.0);

        let mut loaded = City::load(&save(&city)).ok().unwrap();
        for _ in 0..100 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert!(save(&city) == save(&loaded));
    }
}
