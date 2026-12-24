//! Water with its beaches, and rock. They are painted like all flat ground, but end inside
//! their cell, where the map has grass below.

use prism_game::scene::extras::Patch;

use crate::ground::{Light, blend, noise, scaled, soft_band};

const SAND: Light = [0.87, 0.79, 0.59];
const FOAM: Light = [0.93, 0.97, 0.95];
const SHALLOW: Light = [0.37, 0.68, 0.68];
const DEEP: Light = [0.15, 0.37, 0.53];
const ROCK: Light = [0.57, 0.545, 0.5];

/// Smooth, from -1 to 1, and the same at opposite edges of a cell.
fn endless(x: f64, y: f64, frequency: i64, seed: i64) -> f64 {
    let place = |it: f64| (it + 0.5) * frequency as f64;
    let (x, y) = (place(x), place(y));
    let (column, row) = (x.floor(), y.floor());
    let ease = |it: f64| it * it * (3.0 - 2.0 * it);
    let (dx, dy) = (ease(x - column), ease(y - row));
    let corner = |a: i64, b: i64| {
        let a = (column as i64 + a).rem_euclid(frequency);
        let b = (row as i64 + b).rem_euclid(frequency);
        let hash = a * 374_761_393 + b * 668_265_263 + seed * 1_442_695_041;
        let hash = hash as u32;
        let hash = (hash ^ (hash >> 13)).wrapping_mul(1_274_126_177);
        f64::from((hash ^ (hash >> 16)) & 0xffff) / 32_767.5 - 1.0
    };
    let above = corner(0, 0) * (1.0 - dx) + corner(1, 0) * dx;
    let below = corner(0, 1) * (1.0 - dx) + corner(1, 1) * dx;
    above * (1.0 - dy) + below * dy
}

fn eased(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

pub struct Wild {
    patch: Patch,
    seed: i64,
}

impl Wild {
    pub fn new(patch: Patch, style: usize) -> Self {
        Self {
            patch,
            seed: 7000 + style as i64 * 53,
        }
    }

    /// Noise that meets that of all other cells at the edge, and differs inside.
    fn rough(&self, x: f64, y: f64, frequency: i64, seed: i64) -> f64 {
        let inside = eased((0.5 - x.abs().max(y.abs())) / 0.22);
        let all = endless(x, y, frequency, seed);
        let own = noise(x, y, frequency as f64, self.seed + seed);
        all * (1.0 - inside) + own * inside
    }

    /// How far it is to where the ground differs, in cells. At most 1.
    fn off_edge(&self, x: f64, y: f64) -> f64 {
        const ROUND: f64 = 0.42;
        let to_side = [0.5 + y, 0.5 - x, 0.5 - y, 0.5 + x];
        let is_other = |at: usize| self.patch.others & 1 << (at % 8) != 0;
        let distances = (0..8).filter_map(|at| {
            let (side, next) = (to_side[at / 2], to_side[(at / 2 + 1) % 4]);
            if at % 2 == 0 {
                is_other(at).then_some(side)
            } else if is_other(at) {
                Some(side.hypot(next))
            } else if is_other(at + 7) && is_other(at + 1) && side.max(next) < ROUND {
                // Round where two sides meet.
                Some(ROUND - (ROUND - side).hypot(ROUND - next))
            } else {
                None
            }
        });
        distances.fold(1.0, f64::min)
    }

    /// The color, and how much of the ground below it covers.
    pub fn at(&self, x: f64, y: f64) -> (Light, f64) {
        let distance = self.off_edge(x, y);
        // Grass ends in tufts.
        let tufts = self.rough(x, y, 9, 1) * 0.028 + self.rough(x, y, 31, 2) * 0.02;
        let cover = ((distance - 0.062 - tufts) / 0.022 + 0.5).clamp(0.0, 1.0);
        let color = if self.patch.is_water {
            self.water(x, y, distance)
        } else {
            self.rock(x, y, distance)
        };
        // The edge of the grass shades what is next to it.
        let shade = soft_band(distance - tufts, 0.0, 0.085, 0.03) * 0.22;
        (scaled(color, 1.0 - shade), cover)
    }

    fn water(&self, x: f64, y: f64, distance: f64) -> Light {
        let bends = self.rough(x, y, 3, 3) * 0.055 + self.rough(x, y, 8, 4) * 0.022;
        // Far out there is no trace of the shore.
        let off = distance + bends * (1.0 - eased((distance - 0.5) / 0.4));
        let line = 0.25;
        if off < line - 0.02 {
            let grain = self.rough(x, y, 60, 5) * 0.035 + self.rough(x, y, 14, 6) * 0.03;
            let wet = eased((off - line + 0.08) / 0.06);
            let is_pebble = self.rough(x, y, 48, 7) > 0.8;
            let sand = scaled(SAND, 1.0 + grain - if is_pebble { 0.16 } else { 0.0 });
            return blend(sand, [0.66, 0.59, 0.43], wet * 0.75);
        }
        let mut color = blend(SHALLOW, DEEP, eased((off - line) / 0.68));
        color = blend([0.7, 0.75, 0.6], color, eased((off - line) / 0.12));
        // Swell that catches the light on one side.
        let height = |x: f64, y: f64| self.rough(x, y, 5, 8) * 0.5 + self.rough(x, y, 13, 9) * 0.3;
        let slope = height(x, y) - height(x + 0.008, y + 0.016);
        color = scaled(color, 1.0 + slope * 0.75 + self.rough(x, y, 3, 10) * 0.025);
        let glint = eased((slope - 0.13) / 0.12);
        color = blend(color, [0.75, 0.9, 0.93], glint * 0.35);
        // Light focused on the bottom fades under the surf and in deeper water.
        let visible = eased((off - 0.37) / 0.1) * eased((0.78 - off) / 0.22);
        if visible > 0.0 {
            let ripple = self.rough(x, y, 9, 12) + 0.32 * self.rough(x, y, 19, 13);
            let ridge = eased(1.0 - ripple.abs() / 0.16);
            color = blend(color, [0.91, 0.98, 0.8], 0.38 * visible * ridge);
        }
        let lace = self.rough(x, y, 22, 11);
        let foam = soft_band(off, line - 0.02, line + 0.022, 0.014) * (0.88 + 0.12 * lace);
        let second = soft_band(off, 0.345, 0.37, 0.018) * eased(0.35 + 1.6 * lace) * 0.6;
        blend(color, FOAM, foam.max(second))
    }

    fn rock(&self, x: f64, y: f64, distance: f64) -> Light {
        let height = |x: f64, y: f64| {
            // Blocks with creases between them.
            let ridge = |frequency, seed| 1.0 - self.rough(x, y, frequency, seed).abs() * 2.0;
            ridge(3, 21) * 0.62 + ridge(7, 22) * 0.2 + self.rough(x, y, 19, 23) * 0.06
        };
        let here = height(x, y);
        let slope = here - height(x - 0.006, y - 0.013);
        let grain = self.rough(x, y, 70, 24) * 0.05;
        let mut color = scaled(ROCK, 1.0 + grain - (slope * 1.5).clamp(-0.3, 0.34));
        let warm = self.rough(x, y, 5, 25);
        color = blend(color, [0.62, 0.55, 0.43], warm * 0.5);
        let moss = eased((self.rough(x, y, 4, 26) - 0.3) / 0.4) * 0.35;
        let edge = eased((0.3 - distance) / 0.25) * 0.5;
        blend(
            color,
            [0.42, 0.5, 0.27],
            (moss + edge * (0.5 + here * 0.5)).min(0.7),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wild(is_water: bool, others: u8, style: usize) -> Wild {
        Wild::new(Patch { is_water, others }, style)
    }

    #[test]
    fn sunlight_forms_sparse_bright_ridges_only_in_the_shallows() {
        let water = wild(true, 1, 0);
        let mut bright = 0;
        for i in 0..1024 {
            let x = f64::from(i) / 1024.0 - 0.5;
            let shallow = water.water(x, 0.02, 0.52);
            let deep = water.water(x, 0.02, 1.0);
            assert!(deep[0] < 0.35);
            if shallow[0] > 0.46 {
                bright += 1;
            }
        }
        assert!((10..300).contains(&bright), "{bright} bright samples");
    }

    #[test]
    fn cells_beside_each_other_have_no_seam() {
        for is_water in [false, true] {
            // Both have a shore in the north, or none.
            for others in [0, 0b0000_0001] {
                let around = |corner| {
                    let is_shore = others != 0;
                    others | if is_shore { corner } else { 0 }
                };
                let west = wild(is_water, around(0b0000_0010), 0);
                let east = wild(is_water, around(0b1000_0000), 1);
                for step in -49..50 {
                    let y = f64::from(step) / 100.0;
                    let ((one, a), (other, b)) = (west.at(0.5, y), east.at(-0.5, y));
                    let off = (0..3).map(|at| (one[at] - other[at]).abs());
                    let off = off.fold((a - b).abs(), f64::max);
                    assert!(off < 0.02, "{is_water} {others} {y}: {one:?} {other:?}");
                }
            }
        }
    }

    #[test]
    fn grass_reaches_into_cells_only_where_the_ground_differs() {
        for is_water in [false, true] {
            let shore = wild(is_water, 0b0000_0001, 2);
            assert!(shore.at(0.1, -0.499).1 < 0.01);
            assert!((shore.at(0.1, 0.3).1 - 1.0).abs() < 1e-9);
            assert!((wild(is_water, 0, 2).at(0.1, -0.499).1 - 1.0).abs() < 1e-9);
        }
    }
}
