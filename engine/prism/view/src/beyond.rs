//! The land around the map, up to the horizon. Nobody can build there, and only the picture
//! knows it. Near the map it goes on like the land inside, and farther away it turns to hills.

use glam::{Vec2, Vec3};
use prism_game::scene::art::{Catalog, Kind, Plant, choose};
use prism_game::scene::look;
use prism_models::Shelf;

use crate::land::{Basis, Cover, DEPTH, DRAFT};
use crate::lists::{Plot, SKIRT, SQUARE};
use crate::on_ground;
use crate::stage::Thing;
use crate::surface::{EDGE, SIDE, Surface, write_corner, write_plot};

/// How many rings of plots there are. Each is twice as wide as the last one.
const RINGS: u32 = 9;
/// How far away the land stops to look like the map, and where nothing of it is left.
const FADE: (f32, f32) = (24.0, 120.0);
/// Where rivers begin to dry up, and where all have.
const DRY: (f32, f32) = (50.0, 110.0);
/// Up to where all trees stand, and where the last ones do.
const TREES: (f32, f32) = (10.0, 30.0);
/// How far apart hills are. Small ones are only near enough to be seen.
const HILLS: [f32; 5] = [40.0, 95.0, 230.0, 560.0, 1400.0];

/// What is at some place beyond the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wild {
    pub ground: f32,
    /// How high water is, also where there is none.
    pub water: f32,
    pub wet: f32,
    pub forest: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Beyond {
    /// The map without anything that people made.
    basis: Basis,
    /// How steeply the ground leaves the map: to the west, east, north and south.
    slopes: [Vec<f32>; 4],
    /// How high the ground is at the edge, and how much heights differ.
    base: f32,
    relief: f32,
    /// How much of the map is forest.
    wooded: f32,
    pub plots: Vec<Plot>,
    pub surface: Surface,
    /// The lowest and the highest place.
    pub ends: (f32, f32),
}

fn smooth((from, to): (f32, f32), at: f32) -> f32 {
    let at = ((at - from) / (to - from)).clamp(0.0, 1.0);
    at * at * (3.0 - 2.0 * at)
}

fn mix(a: f32, b: f32, share: f32) -> f32 {
    a + (b - a) * share
}

/// Some number from 0 to 1 for a whole place.
fn dice(x: i32, y: i32, kind: u32) -> f32 {
    let mut it = (x as u32).wrapping_mul(0x9e37_79b1)
        ^ (y as u32).wrapping_mul(0x85eb_ca77)
        ^ kind.wrapping_mul(0xc2b2_ae3d);
    it = (it ^ (it >> 15)).wrapping_mul(0x2c1b_3c6d);
    it = (it ^ (it >> 12)).wrapping_mul(0x297a_2d39);
    (it ^ (it >> 15)) as f32 / u32::MAX as f32
}

/// Goes smoothly from -1 to 1 between places that are 1 apart.
fn wave(at: Vec2, kind: u32) -> f32 {
    let from = at.floor();
    let rest = at - from;
    let share = rest * rest * (Vec2::splat(3.0) - 2.0 * rest);
    let (x, y) = (from.x as i32, from.y as i32);
    let row = |y| mix(dice(x, y, kind), dice(x + 1, y, kind), share.x);
    2.0 * mix(row(y), row(y + 1), share.y) - 1.0
}

/// Where something is within a size after it is folded back at each end.
fn folded(at: f32, size: usize) -> f32 {
    let size = size as f32;
    let there = (at + 0.5).rem_euclid(2.0 * size);
    there.min(2.0 * size - there) - 0.5
}

impl Beyond {
    /// `basis` has only what nature made.
    pub fn of(basis: Basis) -> Self {
        let (width, height) = basis.size;
        let side = |count: usize, cell: &dyn Fn(usize, usize) -> usize, depth: usize| {
            // Over a few cells, or each stone at the edge would become a long ridge.
            let inner = 2.min(depth - 1);
            let rise = |along: usize| {
                let up = basis.elevation[cell(along, 0)] - basis.elevation[cell(along, inner)];
                up / inner.max(1) as f32
            };
            let near = |along: usize| {
                let around = along.saturating_sub(3)..=(along + 3).min(count - 1);
                let count = around.clone().count() as f32;
                (around.map(rise).sum::<f32>() / count).clamp(-0.8, 0.8)
            };
            (0..count).map(near).collect::<Vec<_>>()
        };
        let slopes = [
            side(height, &|along, inner| along * width + inner, width),
            side(
                height,
                &|along, inner| along * width + width - 1 - inner,
                width,
            ),
            side(width, &|along, inner| inner * width + along, height),
            side(
                width,
                &|along, inner| (height - 1 - inner) * width + along,
                height,
            ),
        ];
        let is_rim = |cell: &usize| {
            let (x, y) = (cell % width, cell / width);
            x == 0 || y == 0 || x == width - 1 || y == height - 1
        };
        let rim = (0..width * height).filter(is_rim);
        let (count, sum) = rim.fold((0.0, 0.0), |(count, sum), cell| {
            (count + 1.0, sum + basis.elevation[cell])
        });
        let all = basis.elevation.len() as f32;
        let mean = basis.elevation.iter().sum::<f32>() / all;
        let off = basis.elevation.iter().map(|it| (it - mean) * (it - mean));
        let relief = (off.sum::<f32>() / all).sqrt().clamp(0.7, 12.0);
        let trees = basis.cover.iter().filter(|&&it| it == Cover::Forest);
        let wooded = trees.count() as f32 / all;
        let mut beyond = Self {
            basis,
            slopes,
            base: sum / count,
            relief,
            wooded,
            plots: Vec::new(),
            surface: Surface::default(),
            ends: (f32::INFINITY, f32::NEG_INFINITY),
        };
        beyond.lay_out();
        beyond
    }

    /// Whether the map meets its surroundings in the same way as with another basis.
    /// What changes farther inside is not worth new surroundings.
    pub fn fits(&self, other: &Basis) -> bool {
        let (width, height) = self.basis.size;
        let same = |cell: usize| {
            self.basis.elevation[cell] == other.elevation[cell]
                && self.basis.cover[cell] == other.cover[cell]
        };
        self.basis.size == other.size
            && (0..width).all(|x| same(x) && same((height - 1) * width + x))
            && (0..height).all(|y| same(y * width) && same(y * width + width - 1))
    }

    /// How far a place is from the map: to the west, east, north and south, and in all.
    fn away(&self, at: Vec2) -> ([f32; 4], f32) {
        let (width, height) = self.basis.size;
        let sides = [
            -0.5 - at.x,
            at.x - width as f32 + 0.5,
            at.y - 0.5,
            0.5 - height as f32 - at.y,
        ];
        let sides = sides.map(|it| it.max(0.0));
        let across = Vec2::new(sides[0].max(sides[1]), sides[2].max(sides[3]));
        (sides, across.length())
    }

    /// The place on the map that somewhere beyond it is like, as a column and a row.
    fn source(&self, at: Vec2, away: f32) -> Vec2 {
        // Bent more and more, so that nobody sees a mirror.
        let much = 10.0 * smooth((0.0, 40.0), away);
        let bend = Vec2::new(wave(at / 19.0, 1), wave(at / 19.0, 2)) * much;
        let (width, height) = self.basis.size;
        Vec2::new(folded(at.x + bend.x, width), folded(-at.y + bend.y, height))
    }

    fn hills(&self, at: Vec2, away: f32) -> f32 {
        let hills = (10..).zip(HILLS).map(|(kind, wide)| {
            let share = 1.0 - smooth((3.0 * wide, 8.0 * wide), away);
            wave(at / wide, kind) * (wide / 95.0).sqrt() * share
        });
        self.base + self.relief * hills.sum::<f32>()
    }

    /// What is at a place, which should not be on the map.
    pub fn at(&self, at: Vec2) -> Wild {
        let (sides, away) = self.away(at);
        let share = smooth(FADE, away);
        // As much of the hills as of the map.
        let woods = (wave(at / 45.0, 3) + 1.0) / 2.0 - (1.0 - self.wooded);
        let woods = smooth((-0.05, 0.1), woods);
        let hills = if share > 0.0 {
            self.hills(at, away)
        } else {
            self.base
        };
        if share >= 1.0 {
            return Wild {
                ground: hills,
                water: hills - 1.0,
                wet: 0.0,
                forest: woods,
            };
        }
        let source = self.source(at, away);
        let (column, row) = (at.x, -at.y);
        // The ground goes on as steeply as it leaves the map.
        let mut lift = 0.0;
        for (side, slopes) in self.slopes.iter().enumerate() {
            let away = sides[side];
            if away > 0.0 {
                let along = if side < 2 { row } else { column };
                let along = along.clamp(0.0, slopes.len() as f32 - 1.0);
                let (from, rest) = (along as usize, along.fract());
                let slope = mix(slopes[from], slopes[(from + 1).min(slopes.len() - 1)], rest);
                lift += 2.0 * slope * away * smooth((0.0, 1.5), away) * (-away / 7.0).exp();
            }
        }
        let natural = self.basis.natural(source.x, source.y) + lift;
        let level = self.basis.level(source.x, source.y) + lift;
        let wet = self.basis.share_of(Cover::Water, source.x, source.y);
        let wet = wet * (1.0 - smooth(DRY, away));
        let forest = self.basis.share_of(Cover::Forest, source.x, source.y);
        Wild {
            ground: mix(natural, hills, share) - DEPTH * wet,
            water: mix(level, hills, share) - DRAFT,
            wet,
            forest: mix(forest, woods, share) * (1.0 - wet),
        }
    }

    /// Makes the rings: plots with as many corners each, but larger and larger.
    fn lay_out(&mut self) {
        let (width, height) = self.basis.size;
        let mut low = Vec2::new(-0.5, 0.5 - height as f32);
        let mut high = Vec2::new(width as f32 - 0.5, 0.5);
        for ring in 0..RINGS {
            let wide = (SQUARE << ring) as f32;
            let cuts = |low: f32, high: f32| {
                let count = ((high - low) / wide).round().max(1.0) as usize;
                let inner = move |it| low + (high - low) * it as f32 / count as f32;
                let mut cuts = vec![low - wide];
                cuts.extend((0..count).map(inner));
                cuts.extend([high, high + wide]);
                cuts
            };
            let (columns, rows) = (cuts(low.x, high.x), cuts(low.y, high.y));
            for (at, y) in rows.windows(2).enumerate() {
                for (beside, x) in columns.windows(2).enumerate() {
                    let is_outside = at == 0
                        || at == rows.len() - 2
                        || beside == 0
                        || beside == columns.len() - 2;
                    if is_outside {
                        self.lay(Vec2::new(x[0], y[0]), Vec2::new(x[1], y[1]), wide);
                    }
                }
            }
            low -= wide;
            high += wide;
        }
    }

    fn lay(&mut self, low: Vec2, high: Vec2, wide: f32) {
        // One more on each side, to know which way the ground faces there.
        const ALL: usize = EDGE + 2;
        let step = (high - low) / SIDE as f32;
        let spot = |column: usize, row: usize| {
            let (east, south) = (column as f32 - 1.0, row as f32 - 1.0);
            Vec2::new(low.x + step.x * east, high.y - step.y * south)
        };
        let places = (0..ALL * ALL).map(|it| spot(it % ALL, it / ALL));
        let wild: Vec<_> = places.map(|it| self.at(it)).collect();
        let mut plot = Plot {
            at: (0, 0),
            low: low.extend(f32::INFINITY),
            high: high.extend(f32::NEG_INFINITY),
            has_water: false,
            step: step.max_element(),
        };
        let skirt = SKIRT * wide / SQUARE as f32;
        write_plot(|column, row, is_skirt| {
            let (column, row) = (column + 1, row + 1);
            let here = wild[row * ALL + column];
            let facing = |of: fn(&Wild) -> f32| {
                let up = |column: usize, row: usize| of(&wild[row * ALL + column]);
                Vec3::new(
                    (up(column - 1, row) - up(column + 1, row)) / (2.0 * step.x),
                    (up(column, row + 1) - up(column, row - 1)) / (2.0 * step.y),
                    1.0,
                )
                .normalize()
            };
            let at = spot(column, row);
            let down = if is_skirt { skirt } else { 0.0 };
            // Above 0 is how wet it is, and below how much forest.
            let kind = if here.wet > 0.0 {
                here.wet
            } else {
                -here.forest
            };
            let (ground, water) = (at.extend(here.ground - down), at.extend(here.water));
            write_corner(
                ground,
                facing(|it| it.ground),
                kind,
                &mut self.surface.ground,
            );
            write_corner(water, facing(|it| it.water), kind, &mut self.surface.water);
            plot.low.z = plot.low.z.min(ground.z);
            plot.high.z = plot.high.z.max(ground.z);
            if here.wet > 0.0 {
                plot.has_water = true;
                plot.high.z = plot.high.z.max(water.z);
            }
            let ends = (self.ends.0.min(here.ground), self.ends.1.max(here.ground));
            self.ends = ends;
        });
        self.plots.push(plot);
    }

    /// Forests go on beyond the map. They become thinner until only their color is left.
    pub fn trees(&self, art: &Catalog, shelf: &Shelf) -> Vec<Thing> {
        let pictures = art.of(Kind::Plant(Plant::Large));
        let (width, height) = self.basis.size;
        let far = TREES.1 as i32;
        let mut trees = Vec::new();
        for y in -far..height as i32 + far {
            for x in -far..width as i32 + far {
                let at = on_ground(x.into(), y.into());
                let (_, away) = self.away(at);
                let is_map = away == 0.0;
                if is_map || dice(x, y, 4) < smooth(TREES, away) {
                    continue;
                }
                let wild = self.at(at);
                if wild.forest < 0.5 {
                    continue;
                }
                let key = format!("tree:{x},{y}");
                let Some(found) = shelf.find(choose(pictures, &format!("forest-tree|{key}")))
                else {
                    continue;
                };
                let look = look::of_plant(&key);
                trees.push(Thing {
                    model: found.model,
                    at: at.extend(wild.ground),
                    turn: dice(x, y, 5) * std::f32::consts::TAU,
                    size: look.size as f32,
                    dyes: look.dyes,
                    tint: look.tint,
                    seed: dice(x, y, 6),
                });
            }
        }
        trees
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::land::Land;
    use crate::surface::Triangles;
    use prism_city::city::City;

    fn valley() -> City {
        City::mountain_valley().unwrap_or_else(|it| panic!("{}", it.0))
    }

    /// Places along the edge of a map, and which way leads out.
    fn rim(size: (usize, usize)) -> Vec<(Vec2, Vec2)> {
        let (width, height) = (size.0 as f32, size.1 as f32);
        let rows = (0..size.1 * 4).map(|it| 0.5 - it as f32 / 4.0);
        let columns = (0..size.0 * 4).map(|it| it as f32 / 4.0 - 0.5);
        let sides = rows.flat_map(|y| {
            [
                (Vec2::new(-0.5, y), Vec2::NEG_X),
                (Vec2::new(width - 0.5, y), Vec2::X),
            ]
        });
        let ends = columns.flat_map(|x| {
            [
                (Vec2::new(x, 0.5), Vec2::Y),
                (Vec2::new(x, 0.5 - height), Vec2::NEG_Y),
            ]
        });
        sides.chain(ends).collect()
    }

    #[test]
    fn the_land_goes_on_where_the_map_ends() {
        let land = Land::of(&valley(), 1.5);
        let mut rivers = 0;
        for (at, out) in rim(land.size()) {
            let (inside, outside) = (land.height(at), land.beyond.at(at + out * 0.01));
            let step = (inside - outside.ground).abs();
            assert!(step < 0.06, "{at} {inside} {outside:?}");
            if outside.wet > 0.9 {
                // A river does not end there.
                let there = land.beyond.at(at + out * 0.5);
                assert!(there.wet > 0.5, "{at} {there:?}");
                rivers += 1;
            }
        }
        assert!(rivers > 0);
    }

    #[test]
    fn there_are_no_cliffs_that_the_map_does_not_have() {
        let land = Land::of(&valley(), 1.5);
        let steepest = |from: Vec2, count: usize| {
            let step = Vec2::new(0.25, 0.1);
            let ups = (0..count).map(|it| land.height(from + step * it as f32));
            let ups: Vec<_> = ups.collect();
            let steps = ups.windows(2).map(|it| (it[1] - it[0]).abs());
            steps.fold(0.0, f32::max)
        };
        let inside = (0..60).map(|row| steepest(Vec2::new(0.0, -10.0 - row as f32), 400));
        let inside = inside.fold(0.0, f32::max);
        for row in 0..60 {
            let from = Vec2::new(-200.0, 40.0 + 9.0 * row as f32);
            let outside = steepest(from, 2000);
            assert!(outside < 1.6 * inside, "{row} {outside} {inside}");
        }
    }

    #[test]
    fn rings_leave_no_gap_and_only_the_map_out() {
        let land = Land::of(&valley(), 1.5);
        let (width, height) = land.size();
        let plots = &land.beyond.plots;
        let area = |it: &Plot| f64::from(it.high.x - it.low.x) * f64::from(it.high.y - it.low.y);
        let all: f64 = plots.iter().map(area).sum();
        let around = 2.0 * (0..RINGS).map(|it| (SQUARE << it) as f64).sum::<f64>();
        let whole = (width as f64 + around) * (height as f64 + around);
        let expected = whole - (width * height) as f64;
        assert!((all / expected - 1.0).abs() < 1e-4, "{all} {expected}");
        assert!(plots.len() < 400, "{}", plots.len());
        let bytes = plots.len() * crate::surface::CORNERS * crate::surface::CORNER_SIZE;
        assert_eq!(land.beyond.surface.ground.len(), bytes);
        assert_eq!(land.beyond.surface.water.len(), bytes);
        // The first triangle of each looks up.
        let triangle = &Triangles::new().corners[..3];
        for plot in 0..plots.len() {
            let corner = |at: u16| {
                let from = plot * crate::surface::CORNERS + usize::from(at);
                let bytes = &land.beyond.surface.ground[from * crate::surface::CORNER_SIZE..];
                let value = |axis: usize| {
                    let four = &bytes[axis * 4..axis * 4 + 4];
                    f32::from_le_bytes(four.try_into().expect("four bytes"))
                };
                Vec3::new(value(0), value(1), value(2))
            };
            let [a, b, c] = [0, 1, 2].map(|at| corner(triangle[at]));
            assert!((b - a).cross(c - a).z > 0.0);
        }
    }

    #[test]
    fn trees_stand_on_the_ground_around_the_map() {
        let art = Catalog::rich();
        let shelf = Shelf::new(&art);
        let land = Land::of(&valley(), 1.5);
        let trees = land.beyond.trees(&art, &shelf);
        assert!(trees.len() > 500, "{}", trees.len());
        for tree in trees {
            assert_eq!(land.cell_at(tree.at.truncate()), None);
            assert_eq!(tree.at.z, land.height(tree.at.truncate()));
        }
    }

    #[test]
    fn building_far_from_the_edge_keeps_the_surroundings() {
        let mut basis = Land::of(&valley(), 1.5).beyond.basis.clone();
        let beyond = Beyond::of(basis.clone());
        let width = basis.size.0;
        basis.elevation[20 * width + 20] += 1.0;
        assert!(beyond.fits(&basis));
        basis.elevation[20 * width] += 1.0;
        assert!(!beyond.fits(&basis));
    }
}
