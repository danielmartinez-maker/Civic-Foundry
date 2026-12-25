//! Shapes that make up a model. A cell of the map is 1 wide, `x` runs east, `y` north and
//! `z` up. Buildings face south.

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::ops::{Add, Mul, Sub};

use crate::chance::Chance;
use crate::color::{Paint, Rgb, linear, shade};
use crate::ground::Grass;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot(pub f64, pub f64, pub f64);

impl Add for Spot {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0, self.1 + other.1, self.2 + other.2)
    }
}

impl Sub for Spot {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        self + other * -1.0
    }
}

impl Mul<f64> for Spot {
    type Output = Self;
    fn mul(self, by: f64) -> Self {
        Self(self.0 * by, self.1 * by, self.2 * by)
    }
}

impl Spot {
    pub fn cross(self, other: Self) -> Self {
        Self(
            self.1 * other.2 - self.2 * other.1,
            self.2 * other.0 - self.0 * other.2,
            self.0 * other.1 - self.1 * other.0,
        )
    }

    pub fn length(self) -> f64 {
        (self.0 * self.0 + self.1 * self.1 + self.2 * self.2).sqrt()
    }

    /// As long as 1.
    pub fn unit(self) -> Self {
        self * (1.0 / self.length().max(1e-12))
    }

    pub fn toward(self, other: Self, share: f64) -> Self {
        self * (1.0 - share) + other * share
    }
}

/// What a part is painted with.
#[derive(Clone, Debug)]
pub enum Skin {
    Plain(Paint),
    /// Of light that each corner returns.
    Leaves(Vec<[f64; 3]>),
    Lawn(Grass),
}

#[derive(Clone, Debug)]
pub struct Part {
    pub corners: Vec<Spot>,
    pub faces: Vec<Vec<usize>>,
    pub skin: Skin,
    /// Whether it belongs to the garden or yard, which is a picture of its own.
    pub is_flat: bool,
    pub is_smooth: bool,
    /// How wide edges are cut off, so that they catch light.
    pub bevel: f64,
    /// Which of the things it belongs to that have the same size everywhere, such as cars.
    pub thing: Option<usize>,
    /// How many windows a wall of glass has from west to east, from south to north and up.
    pub panes: Option<[usize; 3]>,
}

/// From one end to the other.
pub type Span = (f64, f64);

pub fn span(a: f64, b: f64) -> Span {
    (a.min(b), a.max(b))
}

pub fn middle((a, b): Span) -> f64 {
    (a + b) / 2.0
}

/// What the map can paint in another color. Of dyed parts, it only keeps how light they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dye {
    /// Walls, the paint of vehicles and what people wear above their belt.
    Main,
    /// Roofs, the load of trucks and trousers.
    Second,
    /// Doors, stripes and hair.
    Third,
}

/// For parts that always get another color on the map. Their faint tones tell them apart.
pub const MAIN: Rgb = 0xe6_d8d8;
pub const SECOND: Rgb = 0xd8_e6d8;
pub const THIRD: Rgb = 0xd8_d8e8;

#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub parts: Vec<Part>,
    /// Parts of these colors, or of lighter or darker ones, can be dyed.
    dyes: Vec<(Dye, Rgb)>,
    /// How high its doors are.
    pub doors: Vec<f64>,
    /// How many times something was paved. Later ones lie on earlier ones.
    pavings: usize,
}

impl Scene {
    /// One where the three colors above are dyed.
    pub fn neutral() -> Self {
        let dyes = vec![
            (Dye::Main, MAIN),
            (Dye::Second, SECOND),
            (Dye::Third, THIRD),
        ];
        Self {
            dyes,
            ..Self::default()
        }
    }

    pub fn dye(&mut self, dye: Dye, paint: impl Into<Paint>) {
        self.dyes.push((dye, paint.into().color));
    }

    pub fn dye_of(&self, color: Rgb) -> Option<Dye> {
        if [WHITE, 0xef_e6d0].contains(&color) {
            return None;
        }
        let tone = |color: Rgb| {
            let [red, green, blue] = linear(color);
            let sum = red + green + blue + 1e-9;
            Spot(red / sum, green / sum, blue / sum)
        };
        let distance = |of: Rgb| (tone(of) - tone(color)).length();
        let light = |color: Rgb| linear(color).iter().sum::<f64>() + 1e-9;
        // Many parts are gray, and most of them are not meant.
        let is_same = |of: Rgb| {
            let is_gray = (tone(of) - tone(0x80_8080)).length() < 0.012;
            let is_near = (0.8..1.25).contains(&(light(of) / light(color)));
            distance(of) < 0.012 && (is_near || !is_gray)
        };
        let near = self.dyes.iter().filter(|(_, of)| is_same(*of));
        let nearest = near.min_by(|(_, a), (_, b)| distance(*a).total_cmp(&distance(*b)));
        nearest.map(|&(dye, _)| dye)
    }

    /// A ball, or an egg with another height.
    pub fn ball(&mut self, at: Spot, radius: f64, height: f64, paint: impl Into<Paint>) {
        const AROUND: usize = 12;
        const RINGS: usize = 7;
        let rings = (0..RINGS).flat_map(|ring| {
            let (up, out) = (-1.45 + 2.9 / (RINGS - 1) as f64 * ring as f64).sin_cos();
            (0..AROUND).map(move |step| {
                let (sine, cosine) = (step as f64 * TAU / AROUND as f64).sin_cos();
                at + Spot(cosine * out * radius, sine * out * radius, up * height)
            })
        });
        let side = (0..(RINGS - 1) * AROUND).map(|at| {
            let next = at / AROUND * AROUND + (at + 1) % AROUND;
            vec![at, next, next + AROUND, at + AROUND]
        });
        let last = (RINGS - 1) * AROUND;
        let ends = [(0..AROUND).rev().collect(), (last..last + AROUND).collect()];
        let faces = side.chain(ends).collect();
        self.add(rings.collect(), faces, Skin::Plain(paint.into()))
            .is_smooth = true;
    }

    /// A thin ring that stands along x, such as the wheel of a bicycle.
    pub fn ring(&mut self, at: Spot, radius: f64, thickness: f64, paint: impl Into<Paint> + Copy) {
        const STEPS: usize = 14;
        let point = |step: usize| {
            let (sine, cosine) = (step as f64 * TAU / STEPS as f64).sin_cos();
            at + Spot(cosine * radius, 0.0, sine * radius)
        };
        for step in 0..STEPS {
            self.rod(point(step), point(step + 1), thickness, paint, 5);
        }
    }

    pub fn add(&mut self, corners: Vec<Spot>, faces: Vec<Vec<usize>>, skin: Skin) -> &mut Part {
        self.parts.push(Part {
            corners,
            faces,
            skin,
            is_flat: false,
            is_smooth: false,
            bevel: 0.0,
            thing: None,
            panes: None,
        });
        self.parts.last_mut().expect("one was just added")
    }

    /// Two rings of corners, the second above the first, with walls between them.
    pub fn solid(&mut self, corners: Vec<Spot>, paint: impl Into<Paint>) {
        self.prism(corners, paint.into());
    }

    /// The side of `corners` joined with that of a second ring above them.
    fn prism(&mut self, corners: Vec<Spot>, paint: Paint) -> &mut Part {
        let count = corners.len() / 2;
        let mut faces = vec![(0..count).rev().collect(), (count..2 * count).collect()];
        faces.extend((0..count).map(|at| {
            let next = (at + 1) % count;
            vec![at, next, next + count, at + count]
        }));
        self.add(corners, faces, Skin::Plain(paint))
    }

    pub fn cuboid(
        &mut self,
        (x0, x1): Span,
        (y0, y1): Span,
        (z0, z1): Span,
        paint: impl Into<Paint>,
        bevel: f64,
    ) -> &mut Part {
        let ring = |z| [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Spot(x, y, z));
        let part = self.prism([ring(z0), ring(z1)].concat(), paint.into());
        part.bevel = bevel;
        part
    }

    /// A cuboid that belongs to the ground.
    pub fn flat(&mut self, xs: Span, ys: Span, zs: Span, paint: impl Into<Paint>) {
        self.cuboid(xs, ys, zs, paint, 0.0).is_flat = true;
    }

    /// A rod with another radius at each end.
    pub fn cone(
        &mut self,
        from: Spot,
        to: Spot,
        (low, high): (f64, f64),
        paint: impl Into<Paint>,
        sides: usize,
    ) {
        let axis = (to - from).unit();
        let any = if axis.2.abs() > 0.9 {
            Spot(1.0, 0.0, 0.0)
        } else {
            Spot(0.0, 0.0, 1.0)
        };
        let right = any.cross(axis).unit();
        let other = axis.cross(right);
        let ring = |middle: Spot, radius: f64| {
            (0..sides).map(move |at| {
                let (sine, cosine) = (at as f64 * TAU / sides as f64).sin_cos();
                middle + right * (cosine * radius) + other * (sine * radius)
            })
        };
        let corners = ring(from, low).chain(ring(to, high)).collect();
        self.prism(corners, paint.into());
    }

    pub fn rod(
        &mut self,
        from: Spot,
        to: Spot,
        radius: f64,
        paint: impl Into<Paint>,
        sides: usize,
    ) {
        self.cone(from, to, (radius, radius), paint, sides);
    }

    /// A flat panel that is thicker to its front.
    pub fn slab(&mut self, corners: &[Spot], thickness: f64, paint: impl Into<Paint>) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .unit();
        let above = corners.iter().map(|&it| it + normal * thickness);
        self.prism(corners.iter().copied().chain(above).collect(), paint.into());
    }

    /// A side of a roof, in rows that overlap, so that each has its own shadow. The corners
    /// are the two at the eave and then the two at the ridge, all the way around.
    pub fn shingles(&mut self, corners: [Spot; 4], color: Rgb, chance: &mut Chance) {
        const ROWS: usize = 11;
        let [left, right, right_top, left_top] = corners;
        let normal = (right - left).cross(left_top - left).unit();
        for row in 0..ROWS {
            let from = row as f64 / ROWS as f64;
            let to = f64::min(1.0, (row as f64 + 1.25) / ROWS as f64);
            let lift = normal * 0.007;
            let row = [
                left.toward(left_top, from) + lift,
                right.toward(right_top, from) + lift,
                right.toward(right_top, to),
                left.toward(left_top, to),
            ];
            self.slab(&row, 0.006, shade(color, chance.between(0.95, 1.05)));
        }
    }

    pub fn lawn(&mut self, seed: usize, wild: f64) {
        // It goes beyond the cell, so that its edge can be cut off later.
        let corners = [(-0.6, -0.6), (0.6, -0.6), (0.6, 0.6), (-0.6, 0.6)];
        let corners = corners.map(|(x, y)| Spot(x, y, 0.0)).to_vec();
        let skin = Skin::Lawn(Grass::new(seed as i64, wild));
        self.add(corners, vec![vec![0, 1, 2, 3]], skin).is_flat = true;
    }

    /// Paving, with joints that far apart.
    pub fn paved(&mut self, xs: Span, ys: Span, color: Rgb, joints: Option<f64>) {
        let z = 0.004 + 0.0007 * self.pavings as f64;
        self.pavings += 1;
        self.paved_up_to(z, xs, ys, color, joints);
    }

    pub fn paved_up_to(&mut self, z: f64, xs: Span, ys: Span, color: Rgb, joints: Option<f64>) {
        self.flat(xs, ys, (-0.01, z), color);
        let Some(joints) = joints else { return };
        let above = (z, z + 0.0006);
        let lines = |(from, to): Span| {
            let count = ((to - from) / joints).round() as usize;
            (1..count).map(move |at| {
                let at = from + at as f64 * joints;
                (at - 0.002, at + 0.002)
            })
        };
        for line in lines(ys) {
            self.flat(xs, line, above, shade(color, 0.8));
        }
        for line in lines(xs) {
            self.flat(line, ys, above, shade(color, 0.8));
        }
    }

    /// Changes the size of all parts from the first of these on, then turns them to the left
    /// and moves them.
    pub fn place(&mut self, first: usize, at: Spot, turn: f64, size: f64) {
        let (sine, cosine) = turn.sin_cos();
        for part in &mut self.parts[first..] {
            part.bevel *= size;
            for corner in &mut part.corners {
                let Spot(x, y, z) = *corner * size;
                *corner = at + Spot(x * cosine - y * sine, x * sine + y * cosine, z);
            }
        }
    }

    /// Makes all since `first` a thing that keeps its size when a building is raised.
    pub fn keep(&mut self, first: usize) {
        for part in &mut self.parts[first..] {
            part.thing = Some(first);
        }
    }

    /// Makes floors, doors and all else higher, but only lifts what keeps its size.
    pub fn raise(&mut self, by: f64) {
        self.doors.iter_mut().for_each(|it| *it *= by);
        let mut feet = HashMap::new();
        for part in &self.parts {
            let Some(thing) = part.thing else { continue };
            let foot = feet.entry(thing).or_insert(f64::MAX);
            *foot = part.corners.iter().fold(*foot, |low, it| low.min(it.2));
        }
        for part in &mut self.parts {
            let lift = part.thing.map(|it| feet[&it] * (by - 1.0));
            for corner in &mut part.corners {
                corner.2 = lift.map_or(corner.2 * by, |lift| corner.2 + lift);
            }
        }
    }

    /// Stretches all since `first`, before it is put in its place.
    pub fn stretch(&mut self, first: usize, [x, y, z]: [f64; 3]) {
        for corner in self.parts[first..]
            .iter_mut()
            .flat_map(|it| &mut it.corners)
        {
            *corner = Spot(corner.0 * x, corner.1 * y, corner.2 * z);
        }
    }

    /// Leaves around dark middles.
    pub fn leaves(
        &mut self,
        tufts: &[Tuft],
        colors: &[Rgb],
        chance: &mut Chance,
        size: f64,
        density: f64,
    ) {
        let low = tufts
            .iter()
            .map(|it| it.at.2 - it.height)
            .fold(f64::MAX, f64::min);
        let high = tufts
            .iter()
            .map(|it| it.at.2 + it.height)
            .fold(f64::MIN, f64::max);
        let (mut corners, mut lights) = (Vec::new(), Vec::new());
        for tuft in tufts {
            let stretch = |it: Spot, by: f64| {
                let (width, height) = (tuft.width * by, tuft.height * by);
                tuft.at + Spot(it.0 * width, it.1 * width, it.2 * height)
            };
            let surface = 2.0 * TAU * tuft.width * tuft.height;
            let count = (surface / (size * size) * 0.95 * density).max(50.0) as usize;
            for _ in 0..count {
                let mut any = || Spot(chance.normal(), chance.normal(), chance.normal());
                let normal = any().unit();
                let tilted = normal + any() * 0.55;
                let side = tilted.cross(any()).unit();
                let other = tilted.cross(side).unit();
                let middle = stretch(normal, chance.between(0.84, 1.07));
                let half = size * chance.between(0.45, 0.8);
                corners.extend([
                    middle - side * half,
                    middle - other * (half * 0.7),
                    middle + side * half,
                    middle + other * (half * 0.7),
                ]);
                let rise = (middle.2 - low) / (high - low).max(1e-6);
                let light = chance.between(0.86, 1.14) * (0.98 + 0.42 * rise);
                let color = linear(chance.pick(colors)).map(|it| it * light);
                lights.extend([color; 4]);
            }
            let rings = (0..6).flat_map(|ring| {
                let (up, out) = (-1.4 + 2.8 / 5.0 * f64::from(ring)).sin_cos();
                (0..10).map(move |at| {
                    let (sine, cosine) = (f64::from(at) * TAU / 10.0).sin_cos();
                    Spot(cosine * out, sine * out, up)
                })
            });
            let core = rings.map(|it| stretch(it, 0.86)).collect();
            let faces = (0..50).map(|at| {
                let next = at / 10 * 10 + (at + 1) % 10;
                vec![at, next, next + 10, at + 10]
            });
            let skin = Skin::Plain(shade(colors[0], 0.8).into());
            self.add(core, faces.collect(), skin).is_smooth = true;
        }
        let faces = (0..corners.len()).step_by(4);
        let faces = faces.map(|at| (at..at + 4).collect()).collect();
        self.add(corners, faces, Skin::Leaves(lights));
    }
}

/// An egg of leaves.
#[derive(Clone, Copy, Debug)]
pub struct Tuft {
    pub at: Spot,
    /// Half of it.
    pub width: f64,
    /// Half of it.
    pub height: f64,
}

/// One side of a building, for all that is on it.
#[derive(Clone, Copy, Debug)]
pub enum Wall {
    Front(f64),
    Back(f64),
    Right(f64),
    Left(f64),
}

pub const WHITE: Rgb = 0xf7_f4ea;
pub const WINDOW: Paint = crate::color::Finish::Glass.on(0x5f_8ba6);

impl Wall {
    /// `across` runs from left to right as seen from outside, and `out` away from the wall.
    pub fn cuboid(
        self,
        scene: &mut Scene,
        across: Span,
        zs: Span,
        out: Span,
        paint: impl Into<Paint>,
    ) {
        let back = (-across.1, -across.0);
        let (xs, ys) = match self {
            Self::Front(at) => (across, (at - out.1, at - out.0)),
            Self::Back(at) => (back, (at + out.0, at + out.1)),
            Self::Right(at) => ((at + out.0, at + out.1), across),
            Self::Left(at) => ((at - out.1, at - out.0), back),
        };
        scene.cuboid(xs, ys, zs, paint, 0.0);
    }

    /// Whether `across` runs north, as things on other sides are mirrored.
    pub fn along(self, north: f64) -> f64 {
        match self {
            Self::Left(_) | Self::Back(_) => -north,
            _ => north,
        }
    }

    pub fn window(
        self,
        scene: &mut Scene,
        across: f64,
        z: f64,
        (width, height): (f64, f64),
        trim: Rgb,
        shutters: Option<Rgb>,
    ) {
        let (half, top) = (width / 2.0, z + height);
        let around = |by: f64| (across - half - by, across + half + by);
        let bar = z + height * 0.52;
        let sill = (z - 0.015, z - 0.008);
        self.cuboid(
            scene,
            around(0.009),
            (z - 0.009, top + 0.011),
            (-0.004, 0.007),
            trim,
        );
        self.cuboid(scene, around(0.0), (z, top), (0.0, 0.0085), WINDOW);
        self.cuboid(
            scene,
            (across - 0.002, across + 0.002),
            (z, top),
            (0.0, 0.0105),
            trim,
        );
        self.cuboid(scene, around(0.0), (bar, bar + 0.004), (0.0, 0.0105), trim);
        self.cuboid(scene, around(0.013), sill, (0.0, 0.016), trim);
        for side in [-1.0, 1.0] {
            let Some(color) = shutters else { break };
            let at = across + side * (half + 0.023);
            let zs = (z - 0.005, top + 0.005);
            self.cuboid(scene, (at - 0.013, at + 0.013), zs, (0.0, 0.009), color);
        }
    }

    pub fn door(
        self,
        scene: &mut Scene,
        across: f64,
        z: f64,
        (width, height): (f64, f64),
        color: Rgb,
        trim: Rgb,
    ) {
        use crate::color::Finish::{Metal, Satin};
        scene.doors.push(height);
        let part = |from: f64, to: f64| (across + width * from, across + width * to);
        let up = |from: f64, to: f64| (z + height * from, z + height * to);
        let frame = (across - width / 2.0 - 0.01, across + width / 2.0 + 0.01);
        self.cuboid(scene, frame, (z, z + height + 0.012), (-0.004, 0.006), trim);
        self.cuboid(
            scene,
            part(-0.5, 0.5),
            up(0.0, 1.0),
            (0.0, 0.009),
            Satin.on(color),
        );
        self.cuboid(scene, part(-0.3, 0.3), up(0.62, 0.9), (0.0, 0.011), WINDOW);
        self.cuboid(
            scene,
            part(0.32, 0.4),
            up(0.44, 0.52),
            (0.0, 0.015),
            Metal.on(0xe6_c766),
        );
    }
}

/// How a gable roof looks.
#[derive(Clone, Copy, Debug)]
pub struct Gable {
    pub color: Rgb,
    pub wall: Paint,
    /// Whether the ridge runs from the front to the back.
    pub is_deep: bool,
    /// How far it goes beyond the walls.
    pub over: f64,
}

pub fn gable_roof(
    scene: &mut Scene,
    xs: Span,
    ys: Span,
    (z, rise): (f64, f64),
    gable: Gable,
    chance: &mut Chance,
) {
    let Gable {
        color,
        wall,
        is_deep,
        over,
    } = gable;
    // As if the ridge ran from west to east, and then turned to the left if it does not.
    let ((a0, a1), (b0, b1)) = if is_deep {
        (ys, (-xs.1, -xs.0))
    } else {
        (xs, ys)
    };
    let first = scene.parts.len();
    let ridge = middle((b0, b1));
    let low = z - rise * over / ((b1 - b0) / 2.0);
    let top = z + rise;
    let (from, to) = (a0 - over, a1 + over);
    let (front, back) = (b0 - over, b1 + over);
    let (left, right) = (Spot(from, ridge, top), Spot(to, ridge, top));
    let eaves = [Spot(from, front, low), Spot(to, front, low)];
    scene.shingles([eaves[0], eaves[1], right, left], color, chance);
    let eaves = [Spot(to, back, low), Spot(from, back, low)];
    scene.shingles([eaves[0], eaves[1], left, right], color, chance);
    let cap = (ridge - 0.009, ridge + 0.009);
    scene.cuboid(
        (from, to),
        cap,
        (top - 0.002, top + 0.013),
        shade(color, 0.85),
        0.004,
    );
    for (at, side) in [(a0, -1.0), (a1, 1.0)] {
        let mut end = [
            Spot(at, b0, z),
            Spot(at, b1, z),
            Spot(at, ridge, top - 0.004),
        ];
        if side < 0.0 {
            end.reverse();
        }
        scene.slab(&end, 0.002, wall);
        let at = at + side * over;
        for eave in [front, back] {
            let peak = Spot(at, ridge, top + 0.002);
            scene.rod(Spot(at, eave, low + 0.002), peak, 0.0075, WHITE, 4);
        }
    }
    let gutter = (low - 0.006, low + 0.008);
    scene.cuboid(
        (from, to),
        (front - 0.008, front + 0.002),
        gutter,
        WHITE,
        0.0,
    );
    scene.cuboid((from, to), (back - 0.002, back + 0.008), gutter, WHITE, 0.0);
    if is_deep {
        scene.place(first, Spot(0.0, 0.0, 0.0), TAU / 4.0, 1.0);
    }
}

pub fn hip_roof(
    scene: &mut Scene,
    (x0, x1): Span,
    (y0, y1): Span,
    (z, rise): (f64, f64),
    (color, over): (Rgb, f64),
    chance: &mut Chance,
) {
    let (x0, x1, y0, y1) = (x0 - over, x1 + over, y0 - over, y1 + over);
    let z = z - 0.012;
    scene.cuboid((x0, x1), (y0, y1), (z - 0.012, z + 0.002), WHITE, 0.003);
    let (mx, my, top) = (middle((x0, x1)), middle((y0, y1)), z + rise);
    let is_wide = x1 - x0 >= y1 - y0;
    let (a, b) = if is_wide {
        let inset = (y1 - y0) / 2.0;
        (Spot(x0 + inset, my, top), Spot(x1 - inset, my, top))
    } else {
        let inset = (x1 - x0) / 2.0;
        (Spot(mx, y0 + inset, top), Spot(mx, y1 - inset, top))
    };
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Spot(x, y, z));
    let tops = if is_wide {
        [[b, a], [b, b], [a, b], [a, a]]
    } else {
        [[a, a], [b, a], [b, b], [a, b]]
    };
    for (at, [right, left]) in tops.into_iter().enumerate() {
        let eave = [corners[at], corners[(at + 1) % 4]];
        scene.shingles([eave[0], eave[1], right, left], color, chance);
    }
    let ridge = shade(color, 0.86);
    scene.rod(a, b + Spot(1e-5, 0.0, 0.0), 0.008, ridge, 6);
    for corner in corners {
        let near = if (a - corner).length() <= (b - corner).length() {
            a
        } else {
            b
        };
        scene.rod(corner + Spot(0.0, 0.0, 0.004), near, 0.0065, ridge, 6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_of_solids_look_outside() {
        let mut scene = Scene::default();
        scene.cuboid((-1.0, 1.0), (-1.0, 1.0), (-1.0, 1.0), 0u32, 0.0);
        scene.rod(Spot(0.0, 0.0, -1.0), Spot(0.0, 0.0, 1.0), 0.5, 0u32, 7);
        for part in &scene.parts {
            for face in &part.faces {
                let [a, b, c] = [0, 1, 2].map(|at| part.corners[face[at]]);
                let normal = (b - a).cross(c - b);
                assert!(normal.0 * a.0 + normal.1 * a.1 + normal.2 * a.2 > 0.0);
            }
        }
    }
}
