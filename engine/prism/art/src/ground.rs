//! Ground that is flat on the map: grass, the floor of forests, and streets. They are painted
//! right into the shape of a cell, as flat ground in even light gains nothing from Blender.
//! Here `y` runs south, as on the map, and the middle of a cell is at 0.

use std::f64::consts::PI;

use prism_game::scene::extras::{Paving, RoadKind};

use crate::chance::Chance;

pub type Light = [f64; 3];

const GRASS: Light = [0.475, 0.606, 0.292];

/// Smooth, from -1 to 1.
pub fn noise(x: f64, y: f64, frequency: f64, seed: i64) -> f64 {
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

pub fn blend(from: Light, to: Light, share: f64) -> Light {
    let share = share.clamp(0.0, 1.0);
    [0, 1, 2].map(|at| from[at] * (1.0 - share) + to[at] * share)
}

pub fn scaled(light: Light, by: f64) -> Light {
    light.map(|it| it * by)
}

/// 1 between two distances and 0 elsewhere, with soft edges.
pub fn soft_band(distance: f64, from: f64, to: f64, soft: f64) -> f64 {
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

const LINE: Light = [0.93, 0.92, 0.87];

/// Half the width of the asphalt. People on the map walk 0.415 off the middle.
fn half(kind: RoadKind) -> f64 {
    match kind {
        RoadKind::Local => 0.275,
        RoadKind::Collector => 0.34,
        RoadKind::Arterial => 0.385,
    }
}

pub struct Street {
    paving: Paving,
    seed: i64,
    grass: Grass,
    patches: Vec<Patch>,
    cracks: Vec<Crack>,
    manhole: Option<(f64, f64)>,
}

impl Street {
    pub fn new(paving: Paving, style: usize) -> Self {
        let arms = paving.arms.iter().enumerate();
        let mask: usize = arms
            .map(|(side, it)| usize::from(it.is_some()) << side)
            .sum();
        let first = match paving.kind {
            RoadKind::Local => 0,
            RoadKind::Collector => 5000,
            RoadKind::Arterial => 10_000,
        };
        let seed = style * 97 + mask * 13 + first;
        let mut chance = Chance::of("street", seed);
        let half = half(paving.kind);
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
            paving,
            seed: seed as i64,
            grass: Grass::new(seed as i64 + 40, 0.0),
            patches,
            cracks,
            // The game puts those of avenues into their lanes.
            manhole: (style.is_multiple_of(3) && paving.kind != RoadKind::Arterial)
                .then_some(manhole),
        }
    }

    fn is_avenue(&self) -> bool {
        self.paving.kind == RoadKind::Arterial
    }

    /// Half the width of the road that leaves to a side, which is never wider here than this
    /// one.
    fn arm(&self, side: usize) -> Option<f64> {
        let arm = self.paving.arms[side]?;
        Some(half(arm).min(half(self.paving.kind)))
    }

    fn is_open(&self, side: usize) -> bool {
        self.paving.arms[side].is_some()
    }

    /// How far off the middle a street ends on a side: as far as those that pass it are wide.
    fn reach(&self, side: usize) -> f64 {
        let passing = [(side + 1) % 4, (side + 3) % 4].map(|it| self.arm(it));
        let widest = |all: &[Option<f64>]| all.iter().flatten().copied().reduce(f64::max);
        let all = [0, 1, 2, 3].map(|it| self.arm(it));
        let widest = widest(&passing).or(widest(&all));
        widest.unwrap_or(half(self.paving.kind))
    }

    /// How far off the asphalt a point is; less than 0 on it. Its corners are round.
    fn off_road(&self, x: f64, y: f64) -> f64 {
        const OUTER: f64 = 0.17;
        const INNER: f64 = 0.085;
        let mut distance = -half(self.paving.kind);
        for (across, up) in [(1, 0), (1, 2), (3, 0), (3, 2)] {
            let (x, y) = (SIDES[across].0 * x, SIDES[up].1 * y);
            if x < 0.0 || y < 0.0 {
                continue;
            }
            // Past the middle, a street gets as narrow as the one that it leads to.
            let edge = |from: usize, to: Option<f64>, along: f64| {
                let from = self.reach(from);
                let share = (along / 0.45).min(1.0);
                from + (to.unwrap_or(from) - from) * share * share * (3.0 - 2.0 * share)
            };
            distance = distance.max(match (self.arm(across), self.arm(up)) {
                (None, None) => {
                    let (dx, dy) = (x - self.reach(across), y - self.reach(up));
                    let corner = (dx + OUTER).max(0.0).hypot((dy + OUTER).max(0.0)) - OUTER;
                    let is_corner = dx > -OUTER && dy > -OUTER;
                    dx.max(dy).max(if is_corner { corner } else { -1.0 })
                }
                (Some(arm), Some(other)) => {
                    let (dx, dy) = (other + INNER - x, arm + INNER - y);
                    INNER - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0)
                }
                (arm @ Some(_), None) => y - edge(up, arm, x),
                (None, arm) => x - edge(across, arm, y),
            });
        }
        distance
    }

    pub fn at(&self, x: f64, y: f64) -> Light {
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
        let worn = noise(x, y, 60.0, self.seed + 7);
        for side in (0..4).filter(|&side| self.is_open(side)) {
            let (dx, dy) = SIDES[side];
            let at = (x * dy + y * dx, x * dx + y * dy);
            asphalt = if self.is_avenue() {
                // Those who come in keep to their right.
                let is_incoming = x * dy - y * dx > 0.0;
                self.avenue_markings(asphalt, side, at, is_incoming, worn)
            } else {
                self.markings(asphalt, side, at, distance, worn)
            };
        }
        if self.is_avenue() {
            asphalt = self.lanes(asphalt, (x, y), worn);
            asphalt = self.median(asphalt, (x, y));
        }
        blend(color, asphalt, road)
    }

    fn is_crossing(&self) -> bool {
        self.paving.arms.iter().flatten().count() >= 3
    }

    /// Grass and the sidewalk, with ramps to where people cross.
    fn beside(&self, x: f64, y: f64, distance: f64) -> Light {
        let seed = self.seed;
        // There is a planted strip along local streets.
        let (from, to) = match self.paving.kind {
            RoadKind::Local => (0.075, 0.19),
            RoadKind::Collector => (0.02, 0.15),
            RoadKind::Arterial => (0.02, 0.2),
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
            let (from, to) = self.zebra(side);
            band(x * dx + y * dy, from - 0.01, to + 0.005)
        };
        let arms = (0..4).filter(|&side| self.is_crossed(side));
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
                let tracks: &[f64] = if self.is_avenue() {
                    &[0.1, 0.17, 0.26, 0.33]
                } else {
                    &[0.075]
                };
                for track in tracks {
                    let off = (across - track) / if self.is_avenue() { 0.02 } else { 0.028 };
                    color = scaled(color, 1.0 + 0.075 * (-off * off).exp());
                }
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

    /// Whether people cross the road to a side on stripes. Avenues that only have a side street
    /// go on without.
    fn is_crossed(&self, side: usize) -> bool {
        let arms = self.paving.arms;
        let wide = arms.iter().filter(|&&it| it == Some(RoadKind::Arterial));
        let is_through = self.is_avenue()
            && arms[side] == Some(RoadKind::Arterial)
            && arms.contains(&None)
            && wide.count() == 2;
        self.is_open(side) && self.is_crossing() && !is_through
    }

    /// From where to where the stripes are on the way to a side.
    fn zebra(&self, side: usize) -> (f64, f64) {
        let reach = self.reach(side);
        if self.is_avenue() {
            (reach + 0.013, reach + 0.078)
        } else {
            (reach + 0.025, reach + 0.1)
        }
    }

    fn stripes(&self, side: usize, (across, along): (f64, f64), arm: f64) -> f64 {
        let (from, to) = self.zebra(side);
        let is_stripe = (((across + arm) / 0.058).rem_euclid(1.0) - 0.5).abs() < 0.27;
        if self.is_crossed(side) && is_stripe && across.abs() < arm - 0.02 {
            band(along, from, to)
        } else {
            0.0
        }
    }

    /// Stripes and the lines to stop at on the way to one side.
    fn avenue_markings(
        &self,
        asphalt: Light,
        side: usize,
        (across, along): (f64, f64),
        is_incoming: bool,
        worn: f64,
    ) -> Light {
        let paint = 0.86 + worn * 0.14;
        let arm = self.arm(side).unwrap_or_default();
        let color = blend(
            asphalt,
            LINE,
            self.stripes(side, (across, along), arm) * paint,
        );
        if !self.is_crossed(side) || !is_incoming || across.abs() > arm - 0.02 {
            return color;
        }
        let (_, to) = self.zebra(side);
        blend(color, LINE, band(along, to + 0.01, to + 0.03) * paint)
    }

    /// How far a point is off the middle line of an avenue that passes or ends here, how far
    /// along, and which way it leaves. `None` where roads cross.
    fn off_middle(&self, (x, y): (f64, f64)) -> Option<(f64, f64, usize)> {
        let open = (0..4).filter(|&side| self.is_open(side));
        let ways = open.map(|side| {
            let (dx, dy) = SIDES[side];
            let (across, along) = ((x * dy + y * dx).abs(), x * dx + y * dy);
            let off = if along > 0.0 {
                across
            } else {
                across.hypot(along)
            };
            (off, along, side)
        });
        // Of two ways that are as far off, the one that it is on counts.
        let near = ways.min_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
        near.filter(|_| !self.is_crossing())
    }

    /// Lines between lanes and at the edges of an avenue.
    fn lanes(&self, asphalt: Light, at: (f64, f64), worn: f64) -> Light {
        const LANE: f64 = 0.215;
        let paint = 0.86 + worn * 0.14;
        let is_wide = |side: usize| self.paving.arms[side] == Some(RoadKind::Arterial);
        let mut color = asphalt;
        let mut mark = |off: f64, along: f64| {
            let dash = (0.5 - along).rem_euclid(0.25);
            if !(0.0625..=0.1875).contains(&dash) {
                color = blend(color, LINE, band(off, LANE - 0.0055, LANE + 0.0055) * paint);
            }
        };
        if let Some((off, along, side)) = self.off_middle(at) {
            if is_wide(side) {
                mark(off, along);
            }
            return color;
        }
        for side in (0..4).filter(|&side| is_wide(side) && !self.is_crossed(side)) {
            // They go on along the side street.
            let (dx, dy) = SIDES[side];
            let along = at.0 * dx + at.1 * dy;
            if along > 0.0 && is_wide((side + 2) % 4) {
                mark((at.0 * dy + at.1 * dx).abs(), along);
            }
        }
        color
    }

    /// The planted strip in the middle of an avenue, inside a curb.
    fn median(&self, asphalt: Light, (x, y): (f64, f64)) -> Light {
        const WIDTH: f64 = 0.047;
        let is_wide = |side: usize| self.paving.arms[side] == Some(RoadKind::Arterial);
        // Less than 0 on it. It ends in a half circle where the avenue does.
        let is_through = (0..4).filter(|&side| is_wide(side)).count() == 2;
        let distance = |x: f64, y: f64| {
            let (off, along, side) = self.off_middle((x, y))?;
            if !is_wide(side) {
                return None;
            }
            let nose = 0.14 - along;
            let off = if is_through || nose < 0.0 {
                off
            } else {
                off.hypot(nose)
            };
            Some(off - WIDTH)
        };
        let Some(off) = distance(x, y).filter(|&it| it < 0.03) else {
            return asphalt;
        };
        let toward_sun = distance(x + 0.394 * 0.01, y + 0.919 * 0.01).unwrap_or(off);
        let facing = ((toward_sun - off) / 0.01).clamp(-1.0, 1.0);
        let gutter = band(off, 0.0, 0.016) * (0.14 - 0.2 * facing.min(0.0));
        let mut color = scaled(asphalt, 1.0 - gutter);
        let curb = scaled([0.86, 0.84, 0.79], 1.0 + 0.1 * facing);
        color = blend(color, curb, band(off, -1.0, 0.0));
        // Low bushes between grass, some in bloom.
        let clump = noise(x, y, 34.0, self.seed + 21);
        let lit = noise(x + 0.004, y + 0.009, 34.0, self.seed + 21) - clump;
        let leaves = scaled([0.3, 0.45, 0.2], 1.0 - lit * 0.5 + 0.12 * clump);
        let plants = blend(self.grass.at(x, y), leaves, clump * 4.0 + 0.8);
        let is_bloom = clump > 0.15 && noise(x, y, 95.0, self.seed + 22) > 0.42;
        let bloom = [[0.93, 0.62, 0.66], [0.95, 0.87, 0.55]][self.seed as usize % 2];
        let plants = blend(plants, bloom, if is_bloom { 0.75 } else { 0.0 });
        blend(color, plants, band(off, -1.0, -0.013))
    }

    /// Crossings and lanes on the way to one side.
    fn markings(
        &self,
        asphalt: Light,
        side: usize,
        (across, along): (f64, f64),
        distance: f64,
        worn: f64,
    ) -> Light {
        const MIDDLE: Light = [0.95, 0.78, 0.33];
        let (half, paint) = (half(self.paving.kind), 0.86 + worn * 0.14);
        let arm = self.arm(side).unwrap_or_default();
        let stripes = self.stripes(side, (across, along), arm);
        let mut color = blend(asphalt, LINE, stripes * paint);
        // Local streets have no lines, and neither do the ways to them.
        if self.paving.arms[side] == Some(RoadKind::Collector) {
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

    const KINDS: [RoadKind; 3] = [RoadKind::Local, RoadKind::Collector, RoadKind::Arterial];

    fn street(kind: RoadKind, arms: [Option<RoadKind>; 4]) -> Street {
        Street::new(Paving { kind, arms }, 1)
    }

    #[test]
    fn streets_meet_at_the_edge_of_cells() {
        for kind in KINDS {
            for beside in KINDS {
                let one = street(kind, [None, Some(beside), None, Some(kind)]);
                let other = street(beside, [Some(beside), Some(kind), None, Some(kind)]);
                for step in -40..=40 {
                    let y = f64::from(step) / 80.0;
                    let (here, there) = (one.off_road(0.5, y), other.off_road(-0.5, y));
                    // Rounded corners end before the edge.
                    let is_same = (here < 0.0) == (there < 0.0);
                    assert!(is_same || here.abs() < 1e-9, "{y}: {here} {there}");
                }
            }
        }
    }

    #[test]
    fn people_walk_beside_the_asphalt_and_not_on_it() {
        for kind in KINDS {
            for mask in 0..16 {
                let arm = |side: usize| (mask & 1 << side != 0).then_some(kind);
                let street = street(kind, [0, 1, 2, 3].map(arm));
                assert!(street.off_road(0.2, 0.415) > 0.0 || mask & 0b0100 != 0);
            }
        }
    }

    #[test]
    fn plants_are_between_the_lanes_and_not_where_streets_cross() {
        let is_green = |street: &Street, x, y| {
            let [red, green, blue] = street.median([0.3; 3], (x, y));
            (red, green, blue) != (0.3, 0.3, 0.3)
        };
        const WIDE: Option<RoadKind> = Some(RoadKind::Arterial);
        let avenue = street(RoadKind::Arterial, [None, WIDE, None, WIDE]);
        assert!([-0.5, 0.0, 0.5].iter().all(|&x| is_green(&avenue, x, 0.0)));
        // Where the lanes are.
        assert!(!is_green(&avenue, 0.0, 0.135) && !is_green(&avenue, 0.0, -0.295));
        let side_street = Some(RoadKind::Local);
        let crossing = street(RoadKind::Arterial, [side_street, WIDE, None, WIDE]);
        assert!(!is_green(&crossing, 0.0, 0.0));
        let end = street(RoadKind::Arterial, [None, WIDE, None, side_street]);
        assert!(is_green(&end, 0.4, 0.0) && !is_green(&end, -0.4, 0.0));
    }
}
