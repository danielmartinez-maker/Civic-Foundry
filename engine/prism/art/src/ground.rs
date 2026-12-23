//! Ground that is flat on the map: grass, the floor of forests, and streets. They are painted
//! right into the shape of a cell, as flat ground in even light gains nothing from Blender.
//! Here `y` runs south, as on the map, and the middle of a cell is at 0.

use std::f64::consts::PI;

use crate::chance::Chance;

pub type Light = [f64; 3];

const GRASS: Light = [0.475, 0.606, 0.292];

/// Smooth, from -1 to 1.
fn noise(x: f64, y: f64, frequency: f64, seed: i64) -> f64 {
    let (x, y) = (x * frequency + 1000.0, y * frequency + 1000.0);
    let (column, row) = (x.floor(), y.floor());
    let ease = |it: f64| it * it * (3.0 - 2.0 * it);
    let (dx, dy) = (ease(x - column), ease(y - row));
    let corner = |a: i64, b: i64| {
        let (a, b) = (column as i64 + a, row as i64 + b);
        let hash = a * 374_761_393 + b * 668_265_263 + seed * 1_442_695_041;
        let hash = hash as u32;
        let hash = (hash ^ (hash >> 13)).wrapping_mul(1_274_126_177);
        f64::from((hash ^ (hash >> 16)) & 0xffff) / 32_767.5 - 1.0
    };
    let above = corner(0, 0) * (1.0 - dx) + corner(1, 0) * dx;
    let below = corner(0, 1) * (1.0 - dx) + corner(1, 1) * dx;
    above * (1.0 - dy) + below * dy
}

fn blend(from: Light, to: Light, share: f64) -> Light {
    let share = share.clamp(0.0, 1.0);
    [0, 1, 2].map(|at| from[at] * (1.0 - share) + to[at] * share)
}

fn scaled(light: Light, by: f64) -> Light {
    light.map(|it| it * by)
}

/// 1 between two distances and 0 elsewhere, with soft edges.
fn soft_band(distance: f64, from: f64, to: f64, soft: f64) -> f64 {
    let rise = ((distance - from) / soft + 0.5).clamp(0.0, 1.0);
    rise * ((to - distance) / soft + 0.5).clamp(0.0, 1.0)
}

fn band(distance: f64, from: f64, to: f64) -> f64 {
    soft_band(distance, from, to, 0.004)
}

#[derive(Clone, Debug)]
pub struct Grass {
    seed: i64,
    /// From a mown lawn at 0 to a meadow at 1.
    wild: f64,
    /// Where they are, how large and in what color.
    flowers: Vec<(f64, f64, f64, Light)>,
    tufts: Vec<(f64, f64)>,
}

impl Grass {
    pub fn new(seed: i64, wild: f64) -> Self {
        const PETALS: [Light; 3] = [[0.97, 0.95, 0.86], [0.96, 0.84, 0.36], [0.86, 0.72, 0.9]];
        let mut chance = Chance::of("grass", seed as usize);
        let mut place = |reach: f64| (chance.between(-reach, reach), chance.between(-reach, reach));
        let tufts = (0..(34.0 * wild) as usize).map(|_| place(0.47)).collect();
        let flowers = (0..(26.0 * wild) as usize).map(|_| {
            let (x, y) = (chance.between(-0.46, 0.46), chance.between(-0.46, 0.46));
            (x, y, chance.between(0.005, 0.0085), chance.pick(&PETALS))
        });
        Self {
            seed,
            wild,
            flowers: flowers.collect(),
            tufts,
        }
    }

    pub fn at(&self, x: f64, y: f64) -> Light {
        let Self { seed, wild, .. } = *self;
        let tone = noise(x, y, 7.0, seed) * 0.018
            + noise(x, y, 23.0, seed + 1) * 0.03
            + noise(x, y, 61.0, seed + 2) * 0.05
            + noise(x * 1.6, y, 130.0, seed + 3) * 0.05;
        let mut color = scaled(GRASS, 1.0 + tone * (1.0 + 0.5 * wild));
        let dry = (noise(x, y, 17.0, seed + 5) - 0.35).max(0.0) * (0.25 + 0.35 * wild);
        color = blend(color, [0.63, 0.66, 0.35], dry);
        let lush = (noise(x, y, 13.0, seed + 6) - 0.3).max(0.0) * 0.4;
        color = blend(color, [0.36, 0.52, 0.23], lush);
        for &(cx, cy, size, petal) in &self.flowers {
            if (x - cx).hypot(y - cy) < size {
                color = blend(color, petal, 0.9);
            }
        }
        for &(cx, cy) in &self.tufts {
            let share = (1.0 - (x - cx).hypot(y - cy) / 0.02).max(0.0);
            color = blend(color, [0.33, 0.48, 0.2], share * 0.55);
        }
        color
    }
}

pub struct ForestFloor(Grass);

impl ForestFloor {
    pub fn new(seed: i64) -> Self {
        Self(Grass::new(seed, 0.3))
    }

    pub fn at(&self, x: f64, y: f64) -> Light {
        let [red, green, blue] = self.0.at(x, y);
        let color = [red * 0.9, green * 0.92, blue * 0.88];
        let litter = (noise(x, y, 9.0, self.0.seed + 11) - 0.05).max(0.0) * 0.42;
        let color = blend(color, [0.45, 0.43, 0.24], litter);
        let is_leaf = noise(x, y, 70.0, self.0.seed + 12) > 0.72;
        blend(color, [0.62, 0.5, 0.27], if is_leaf { 0.5 } else { 0.0 })
    }
}

/// The way out of a cell on each side, in the order of the bits of a mask.
const SIDES: [(f64, f64); 4] = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];

/// A repaired rectangle: its middle and half its size.
type Patch = (f64, f64, f64, f64);
/// A sealed line: its angle, how far off the middle it is, and how long.
type Crack = (f64, f64, f64);

pub struct Street {
    is_collector: bool,
    /// Which sides are open, one bit for each, from the north to the west.
    mask: usize,
    seed: i64,
    grass: Grass,
    patches: Vec<Patch>,
    cracks: Vec<Crack>,
    manhole: Option<(f64, f64)>,
}

impl Street {
    pub fn new(is_collector: bool, mask: usize, style: usize) -> Self {
        let seed = style * 97 + mask * 13 + if is_collector { 5000 } else { 0 };
        let mut chance = Chance::of("street", seed);
        let half = Self::half(is_collector);
        let patches = (0..chance.below(3)).map(|_| {
            let reach = half * 0.6;
            let (x, y) = (chance.between(-reach, reach), chance.between(-reach, reach));
            (x, y, chance.between(0.03, 0.08), chance.between(0.03, 0.08))
        });
        let patches = patches.collect();
        let cracks = (0..chance.below(3)).map(|_| {
            let (angle, off) = (chance.between(0.0, PI), chance.between(-half, half));
            (angle, off, chance.between(0.06, 0.16))
        });
        let cracks = cracks.collect();
        let reach = half * 0.55;
        let manhole = (chance.between(-reach, reach), chance.between(-reach, reach));
        Self {
            is_collector,
            mask,
            seed: seed as i64,
            grass: Grass::new(seed as i64 + 40, 0.0),
            patches,
            cracks,
            manhole: style.is_multiple_of(3).then_some(manhole),
        }
    }

    /// Of the width of the asphalt. People on the map walk 0.415 off the middle.
    fn half(is_collector: bool) -> f64 {
        if is_collector { 0.34 } else { 0.275 }
    }

    fn is_open(&self, side: usize) -> bool {
        self.mask & (1 << side) != 0
    }

    /// How far off the asphalt a point is; less than 0 on it. Its corners are round.
    fn off_road(&self, x: f64, y: f64) -> f64 {
        const OUTER: f64 = 0.17;
        const INNER: f64 = 0.085;
        let half = Self::half(self.is_collector);
        let mut distance = -half;
        for (side, (dx, dy)) in SIDES.into_iter().enumerate() {
            if !self.is_open(side) {
                distance = distance.max(x * dx + y * dy - half);
            }
        }
        for (across, up) in [(1, 0), (1, 2), (3, 0), (3, 2)] {
            let (x, y) = (SIDES[across].0 * x, SIDES[up].1 * y);
            match (self.is_open(across), self.is_open(up)) {
                (false, false) => {
                    let (dx, dy) = (x - (half - OUTER), y - (half - OUTER));
                    if dx > 0.0 && dy > 0.0 {
                        distance = distance.max(dx.hypot(dy) - OUTER);
                    }
                }
                (true, true) => {
                    let (dx, dy) = (half + INNER - x, half + INNER - y);
                    let block = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - INNER;
                    distance = distance.max(-block);
                }
                _ => {}
            }
        }
        distance
    }

    pub fn at(&self, x: f64, y: f64) -> Light {
        let half = Self::half(self.is_collector);
        let distance = self.off_road(x, y);
        // One side of the curb catches the sun, and the other shades the gutter.
        let toward_sun = self.off_road(x + 0.394 * 0.01, y + 0.919 * 0.01);
        let facing = ((toward_sun - distance) / 0.01).clamp(-1.0, 1.0);
        let road = (-distance / 0.004 + 0.5).clamp(0.0, 1.0);
        let mut color = self.beside(x, y, distance);
        let curb = scaled([0.86, 0.84, 0.79], 1.0 - 0.1 * facing);
        color = blend(color, curb, band(distance, 0.0, 0.02));
        if road == 0.0 {
            return color;
        }
        let mut asphalt = self.asphalt(x, y);
        let gutter = band(distance, -0.026, 0.0);
        asphalt = scaled(asphalt, 1.0 - (0.12 + 0.2 * facing.max(0.0)) * gutter);
        let arms = (0..4).filter(|&side| self.is_open(side));
        for (dx, dy) in arms.map(|side| SIDES[side]) {
            let (across, along) = (x * dy + y * dx, x * dx + y * dy);
            asphalt = self.markings(
                asphalt,
                (across, along),
                distance,
                noise(x, y, 60.0, self.seed + 7),
            );
        }
        debug_assert!(half < 0.415);
        blend(color, asphalt, road)
    }

    fn is_crossing(&self) -> bool {
        self.mask.count_ones() >= 3
    }

    /// Grass and the sidewalk, with ramps to where people cross.
    fn beside(&self, x: f64, y: f64, distance: f64) -> Light {
        let (seed, half) = (self.seed, Self::half(self.is_collector));
        // There is a planted strip along local streets.
        let (from, to) = if self.is_collector {
            (0.02, 0.15)
        } else {
            (0.075, 0.19)
        };
        let grain = noise(x, y, 40.0, seed + 1) * 0.025 + noise(x, y, 120.0, seed + 2) * 0.02;
        let square = ((x + 2.0) * 8.0).floor() as i64 * 7 + ((y + 2.0) * 8.0).floor() as i64 * 13;
        let tone = 0.965 + 0.0175 * square.rem_euclid(5) as f64;
        let mut paving = scaled([0.80, 0.775, 0.725], (1.0 + grain) * tone);
        let off_joint = |it: f64| ((it * 8.0).rem_euclid(1.0) - 0.5).abs();
        if off_joint(x).min(off_joint(y)) < 0.03 {
            paving = blend(paving, [0.62, 0.6, 0.56], 0.7);
        }
        let ramp = |side: usize| {
            let (dx, dy) = SIDES[side];
            band(x * dx + y * dy, half + 0.015, half + 0.105)
        };
        let arms = (0..4).filter(|&side| self.is_crossing() && self.is_open(side));
        let ramp = arms.map(ramp).fold(0.0, f64::max);
        let walk = band(distance, from, to).max(ramp * band(distance, 0.01, to));
        let edge = soft_band(distance, from - 0.008, to + 0.01, 0.012) * 0.35;
        let color = blend(self.grass.at(x, y), [0.36, 0.45, 0.24], edge);
        blend(color, paving, walk)
    }

    fn asphalt(&self, x: f64, y: f64) -> Light {
        let seed = self.seed;
        let grain = noise(x, y, 11.0, seed + 3) * 0.035
            + noise(x, y, 55.0, seed + 4) * 0.035
            + noise(x, y, 170.0, seed + 5) * 0.06;
        let mut color = scaled([0.335, 0.35, 0.37], 1.0 + grain);
        for (side, (dx, dy)) in SIDES.into_iter().enumerate() {
            let (across, along) = ((x * dy + y * dx).abs(), x * dx + y * dy);
            if self.is_open(side) && along > 0.0 {
                // Where wheels have polished it.
                let off = (across - 0.075) / 0.028;
                color = scaled(color, 1.0 + 0.075 * (-off * off).exp());
            }
        }
        for &(cx, cy, width, height) in &self.patches {
            let patch = band(x, cx - width, cx + width) * band(y, cy - height, cy + height);
            color = scaled(color, 1.0 - 0.09 * patch);
        }
        for &(angle, off, reach) in &self.cracks {
            let (sine, cosine) = angle.sin_cos();
            let line = x * cosine + y * sine - off + noise(x, y, 14.0, seed + 9) * 0.02;
            let is_near = (x - cosine * off).hypot(y - sine * off) < reach;
            if line.abs() < 0.0032 && is_near {
                color = blend(color, [0.2, 0.215, 0.235], 0.55);
            }
        }
        if let Some((cx, cy)) = self.manhole {
            let off = (x - cx).hypot(y - cy);
            if off < 0.027 {
                color = [0.27, 0.27, 0.28];
            }
            color = blend(
                color,
                [0.47, 0.47, 0.46],
                soft_band(off, 0.019, 0.026, 0.003) * 0.8,
            );
        }
        color
    }

    /// Crossings and lanes on the way to one side.
    fn markings(
        &self,
        asphalt: Light,
        (across, along): (f64, f64),
        distance: f64,
        worn: f64,
    ) -> Light {
        const LINE: Light = [0.93, 0.92, 0.87];
        const MIDDLE: Light = [0.95, 0.78, 0.33];
        let (half, paint) = (Self::half(self.is_collector), 0.86 + worn * 0.14);
        let mut color = asphalt;
        if self.is_crossing() {
            let stripe = (((across + half) / 0.058).rem_euclid(1.0) - 0.5).abs() < 0.27;
            if stripe && across.abs() < half - 0.02 {
                color = blend(color, LINE, band(along, half + 0.025, half + 0.1) * paint);
            }
        }
        if self.is_collector {
            let start = if self.is_crossing() {
                half + 0.125
            } else {
                0.0
            };
            // Dashes go on across the edge of the cell.
            let dash = (0.5 - along).rem_euclid(0.25);
            if along > start && !(0.0625..=0.1875).contains(&dash) {
                color = blend(color, MIDDLE, band(across.abs(), -1.0, 0.0095) * paint);
            }
            let edge_start = if self.is_crossing() { start } else { -half };
            if along > edge_start && distance < 0.0 {
                let edge = band(across.abs(), half - 0.045, half - 0.034);
                color = blend(color, LINE, edge * paint * 0.65);
            }
        }
        color
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streets_meet_at_the_edge_of_cells() {
        for is_collector in [false, true] {
            let (one, other) = (
                Street::new(is_collector, 0b1010, 1),
                Street::new(is_collector, 0b1111, 2),
            );
            for step in -40..=40 {
                let y = f64::from(step) / 80.0;
                let (here, there) = (one.off_road(0.5, y), other.off_road(-0.5, y));
                // Rounded corners end before the edge.
                assert!(
                    (here - there).abs() < 1e-9 || here > 0.1,
                    "{y}: {here} {there}"
                );
            }
        }
    }

    #[test]
    fn people_walk_beside_the_asphalt_and_not_on_it() {
        for is_collector in [false, true] {
            for mask in 0..16 {
                let street = Street::new(is_collector, mask, 0);
                assert!(street.off_road(0.2, 0.415) > 0.0 || mask & 0b0100 != 0);
            }
        }
    }
}
