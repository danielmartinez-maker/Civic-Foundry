//! Parts of larger buildings: floors behind different facades, balconies, roofs and yards.
//!
//! Buildings here have two forms, and styles of the same form differ only in color. So they
//! share their yards and shadows.

use crate::chance::Chance;
use crate::color::Finish::{Glass, Metal, Satin};
use crate::color::{Paint, Rgb, shade};
use crate::plants::Tree;
use crate::plants::{shrub, slim_tree};
use crate::scene::{Scene, Span, Spot, WHITE, WINDOW, Wall};
use crate::yard::cooler;

pub const FORMS: usize = 2;

/// What styles of a design have in common, and in what they differ.
pub struct Look {
    pub form: usize,
    pub style: usize,
    /// Random numbers that are the same for all styles of a form.
    pub chance: Chance,
}

impl Look {
    pub fn new(name: &str, style: usize) -> Self {
        let form = style % FORMS;
        Self {
            form,
            style,
            chance: Chance::of(name, form),
        }
    }

    /// 1 or -1, as the second form is mirrored.
    pub fn flip(&self) -> f64 {
        if self.form == 0 { 1.0 } else { -1.0 }
    }

    pub fn color(&self, colors: &[Rgb]) -> Rgb {
        colors[self.style % colors.len()]
    }
}

/// From the first to the second, or mirrored to the other side.
pub fn mirrored((from, to): Span, flip: f64) -> Span {
    if flip > 0.0 { (from, to) } else { (-to, -from) }
}

/// Some floors of a building.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub xs: Span,
    pub ys: Span,
    pub z: f64,
    pub floors: usize,
    pub floor: f64,
}

/// How the walls of a block look.
#[derive(Clone, Copy, Debug)]
pub enum Face {
    /// Single windows in a wall.
    Windows {
        wall: Paint,
        trim: Rgb,
        /// About how far apart they are.
        step: f64,
        size: (f64, f64),
    },
    /// Long rows of windows between bands.
    Bands { band: Paint, glass: Paint },
    /// Glass from the bottom to the top, with thin posts.
    Glass {
        glass: Paint,
        post: Paint,
        step: f64,
    },
}

impl Block {
    pub fn top(&self) -> f64 {
        self.z + self.floors as f64 * self.floor
    }

    /// All four sides with their length, as `Wall::cuboid` counts it.
    pub fn walls(&self) -> [(Wall, Span); 4] {
        let (xs, ys) = (self.xs, self.ys);
        [
            (Wall::Front(ys.0), xs),
            (Wall::Right(xs.1), ys),
            (Wall::Back(ys.1), (-xs.1, -xs.0)),
            (Wall::Left(xs.0), (-ys.1, -ys.0)),
        ]
    }

    pub fn build(&self, scene: &mut Scene, face: Face) {
        let (z, top) = (self.z, self.top());
        let paint = match face {
            Face::Windows { wall, .. } => wall,
            Face::Bands { glass, .. } | Face::Glass { glass, .. } => glass,
        };
        let walls = scene.cuboid(self.xs, self.ys, (z, top), paint, 0.002);
        if !matches!(face, Face::Windows { .. }) {
            let step = match face {
                Face::Glass { step, .. } => step,
                _ => 0.15,
            };
            let count = |(from, to): Span| ((to - from) / step).round().max(1.0) as usize;
            walls.panes = Some([count(self.xs), count(self.ys), self.floors]);
        }
        for (wall, (from, to)) in self.walls() {
            let level = |floor: usize| z + floor as f64 * self.floor;
            let evenly = |step: f64| {
                let count = ((to - from) / step).round().max(1.0) as usize;
                (count, (to - from) / count as f64)
            };
            match face {
                Face::Windows {
                    trim, step, size, ..
                } => {
                    let (count, step) = evenly(step);
                    for floor in 0..self.floors {
                        for at in 0..count {
                            let u = from + (at as f64 + 0.5) * step;
                            let z = level(floor) + (self.floor - size.1) * 0.55;
                            plain_window(scene, wall, u, z, size, trim);
                        }
                    }
                }
                Face::Bands { band, .. } => {
                    for floor in 0..self.floors {
                        let zs = (level(floor), level(floor) + self.floor * 0.42);
                        wall.cuboid(scene, (from - 0.008, to + 0.008), zs, (0.0, 0.008), band);
                    }
                    let zs = (top - 0.012, top);
                    wall.cuboid(scene, (from - 0.008, to + 0.008), zs, (0.0, 0.008), band);
                    let (count, step) = evenly(0.075);
                    for at in 0..=count {
                        let u = from + at as f64 * step;
                        wall.cuboid(
                            scene,
                            (u - 0.0025, u + 0.0025),
                            (z, top),
                            (0.0, 0.004),
                            band,
                        );
                    }
                }
                Face::Glass { post, step, .. } => {
                    let (count, step) = evenly(step);
                    for at in 0..=count {
                        let u = from + at as f64 * step;
                        wall.cuboid(scene, (u - 0.003, u + 0.003), (z, top), (0.0, 0.007), post);
                    }
                    for floor in 0..=self.floors {
                        let zs = (level(floor) - 0.004, level(floor) + 0.004);
                        wall.cuboid(scene, (from, to), zs, (0.0, 0.004), post);
                    }
                }
            }
        }
    }

    /// The part of a wall that is `index` of `count` equal parts from its left end.
    pub fn bay((from, to): Span, count: usize, index: usize) -> Span {
        let width = (to - from) / count as f64;
        (
            from + index as f64 * width,
            from + (index + 1) as f64 * width,
        )
    }

    pub fn roof(&self, scene: &mut Scene, look: Parapet) {
        parapet_roof(scene, self.xs, self.ys, self.top(), look);
    }
}

/// With less detail than `Wall::window`, as large buildings have many.
pub fn plain_window(
    scene: &mut Scene,
    wall: Wall,
    across: f64,
    z: f64,
    (width, height): (f64, f64),
    trim: Rgb,
) {
    let around = |by: f64| (across - width / 2.0 - by, across + width / 2.0 + by);
    let zs = (z - 0.012, z + height + 0.006);
    wall.cuboid(scene, around(0.006), zs, (0.0, 0.004), trim);
    wall.cuboid(scene, around(0.0), (z, z + height), (0.0, 0.006), WINDOW);
}

/// A slab with a railing.
pub fn balcony(scene: &mut Scene, wall: Wall, across: Span, z: f64, deep: f64, rail: Paint) {
    wall.cuboid(scene, across, (z - 0.008, z), (0.0, deep), WHITE);
    let zs = (z, z + 0.036);
    wall.cuboid(scene, across, zs, (deep - 0.004, deep), rail);
    for u in [across.0 + 0.002, across.1 - 0.002] {
        wall.cuboid(scene, (u - 0.002, u + 0.002), zs, (0.0, deep), rail);
    }
}

/// How a flat roof looks.
#[derive(Clone, Copy, Debug)]
pub struct Parapet {
    pub wall: Paint,
    pub cap: Rgb,
    pub height: f64,
    pub deck: Rgb,
}

pub fn parapet_roof(scene: &mut Scene, (x0, x1): Span, (y0, y1): Span, z: f64, look: Parapet) {
    const T: f64 = 0.012;
    let Parapet {
        wall,
        cap,
        height,
        deck,
    } = look;
    let top = z + height;
    scene.cuboid((x0, x1), (y0, y1), (z, z + 0.004), deck, 0.0);
    let sides = [
        ((x0, x1), (y0, y0 + T)),
        ((x0, x1), (y1 - T, y1)),
        ((x0, x0 + T), (y0, y1)),
        ((x1 - T, x1), (y0, y1)),
    ];
    for (xs, ys) in sides {
        scene.cuboid(xs, ys, (z, top), wall, 0.0);
    }
    let (a, b, c, d) = (x0 - 0.006, x1 + 0.006, y0 - 0.006, y1 + 0.006);
    let caps = [
        ((a, b), (c, y0 + T)),
        ((a, b), (y1 - T, d)),
        ((a, x0 + T), (y0, y1)),
        ((x1 - T, b), (y0, y1)),
    ];
    for (xs, ys) in caps {
        scene.cuboid(xs, ys, (top, top + 0.009), cap, 0.002);
    }
}

/// Stairs to the roof, and machines beside them.
pub fn roof_machines(scene: &mut Scene, (x, y): (f64, f64), z: f64, wall: impl Into<Paint>) {
    let hut = ((x - 0.055, x + 0.055), (y - 0.045, y + 0.045));
    scene.cuboid(hut.0, hut.1, (z, z + 0.075), wall, 0.003);
    let cap = ((x - 0.061, x + 0.061), (y - 0.051, y + 0.051));
    scene.cuboid(cap.0, cap.1, (z + 0.075, z + 0.083), 0xd8_d4c8u32, 0.002);
    cooler(scene, (x - 0.13, y), z);
}

/// Letters are blocks, as nobody could read them.
pub fn sign(
    scene: &mut Scene,
    wall: Wall,
    (from, to): Span,
    (z, height): Span,
    color: Rgb,
    letters: usize,
) {
    let zs = (z, z + height);
    wall.cuboid(scene, (from, to), zs, (0.0, 0.012), Satin.on(color));
    let step = (to - from) / (letters as f64 + 1.0);
    for letter in 0..letters {
        let u = from + (letter as f64 + 1.0) * step;
        let zs = (z + height * 0.25, z + height * 0.75);
        let across = (u - step * 0.32, u + step * 0.32);
        wall.cuboid(scene, across, zs, (0.01, 0.015), 0xff_f8e6u32);
    }
}

/// A round tank with a rim and a ladder.
pub fn tank(scene: &mut Scene, (x, y): (f64, f64), radius: f64, zs: Span, color: Rgb) {
    let at = |z: f64| Spot(x, y, z);
    scene.rod(at(zs.0), at(zs.1), radius, Satin.on(color), 24);
    for share in [0.34, 0.67] {
        let z = zs.0 + (zs.1 - zs.0) * share;
        scene.rod(at(z), at(z + 0.004), radius + 0.002, shade(color, 0.8), 24);
    }
    scene.rod(
        at(zs.1),
        at(zs.1 + 0.006),
        radius + 0.004,
        shade(color, 1.4),
        24,
    );
    let dome = (zs.1 + 0.006, zs.1 + 0.006 + radius * 0.22);
    let lid = shade(color, 1.2);
    scene.cone(
        at(dome.0),
        at(dome.1),
        (radius * 0.98, radius * 0.2),
        lid,
        24,
    );
    let ladder = ((x - 0.008, x + 0.008), (y - radius - 0.01, y - radius));
    scene.cuboid(ladder.0, ladder.1, zs, 0x6a_7074u32, 0.0);
}

/// A chimney with colored rings.
pub fn stack(scene: &mut Scene, (x, y): (f64, f64), radius: f64, top: f64, color: Rgb, ring: Rgb) {
    let at = |z: f64| Spot(x, y, z);
    scene.cone(at(0.0), at(top), (radius * 1.35, radius), color, 20);
    for share in [0.8, 0.93] {
        let z = top * share;
        let radius = radius * (1.35 - 0.35 * share) + 0.0015;
        scene.rod(at(z), at(z + top * 0.045), radius, ring, 20);
    }
    scene.rod(at(top), at(top + 0.002), radius * 0.8, 0x2c_2e30u32, 20);
}

/// A pipe through all of these places.
pub fn pipe(scene: &mut Scene, places: &[(f64, f64, f64)], radius: f64, color: Rgb) {
    for pair in places.windows(2) {
        let [from, to] = [pair[0], pair[1]].map(|(x, y, z)| Spot(x, y, z));
        scene.rod(from, to, radius, Metal.on(color), 10);
    }
    for &(x, y, z) in places {
        let half = Spot(0.0, 0.0, radius * 1.15);
        let at = Spot(x, y, z);
        scene.rod(at - half, at + half, radius * 1.15, Metal.on(color), 10);
    }
}

/// A door for trucks, with ribs.
pub fn roll_door(scene: &mut Scene, wall: Wall, (from, to): Span, zs: Span, color: Rgb) {
    let frame = (from - 0.008, to + 0.008);
    wall.cuboid(
        scene,
        frame,
        (zs.0, zs.1 + 0.008),
        (0.0, 0.004),
        0x50_565au32,
    );
    wall.cuboid(scene, (from, to), zs, (0.0, 0.006), Satin.on(color));
    let count = ((zs.1 - zs.0) / 0.02).round() as usize;
    for rib in 1..count {
        let z = zs.0 + (zs.1 - zs.0) * rib as f64 / count as f64;
        wall.cuboid(
            scene,
            (from, to),
            (z - 0.001, z + 0.001),
            (0.0, 0.008),
            shade(color, 0.7),
        );
    }
}

/// The trailer of a truck or a container. `turn` 0 points east.
pub fn trailer(scene: &mut Scene, (x, y): (f64, f64), turn: f64, color: Rgb, cab: Option<Rgb>) {
    let first = scene.parts.len();
    const DARK: Rgb = 0x26_2a2d;
    scene.cuboid(
        (-0.12, 0.12),
        (-0.034, 0.034),
        (0.028, 0.11),
        Satin.on(color),
        0.003,
    );
    for rib in 1..8 {
        let x = -0.12 + f64::from(rib) * 0.03;
        scene.cuboid(
            (x - 0.001, x + 0.001),
            (-0.0352, 0.0352),
            (0.03, 0.108),
            shade(color, 0.82),
            0.0,
        );
    }
    let mut wheels = vec![-0.09, -0.06];
    if let Some(cab) = cab {
        scene.cuboid(
            (0.127, 0.182),
            (-0.031, 0.031),
            (0.02, 0.094),
            Satin.on(cab),
            0.006,
        );
        scene.cuboid(
            (0.165, 0.1835),
            (-0.027, 0.027),
            (0.058, 0.086),
            Glass.on(0x2f_4452),
            0.0,
        );
        wheels.extend([0.09, 0.158]);
    }
    for x in wheels {
        for y in [-0.028, 0.028] {
            scene.rod(
                Spot(x, y - 0.007, 0.015),
                Spot(x, y + 0.007, 0.015),
                0.015,
                DARK,
                12,
            );
        }
    }
    scene.stretch(first, [1.3, 1.45, 1.3]);
    scene.place(first, Spot(x, y, 0.004), turn, 1.0);
    scene.keep(first);
}

pub const CONTAINERS: [Rgb; 6] = [
    0xc4_5a3c, 0x3c_7fa6, 0xe0_a33a, 0x5b_9a63, 0xd8_d3c6, 0x7c_5a86,
];

/// How high containers are.
pub const CONTAINER: f64 = 0.086;

/// A steel box that lies along x.
pub fn container(scene: &mut Scene, (x, y): (f64, f64), z: f64, color: Rgb) {
    let first = scene.parts.len();
    let (xs, ys) = ((x - 0.097, x + 0.097), (y - 0.045, y + 0.045));
    scene.cuboid(xs, ys, (z, z + CONTAINER), Satin.on(color), 0.002);
    for rib in 1..10 {
        let x = xs.0 + f64::from(rib) * 0.0194;
        let ys = (ys.0 - 0.0012, ys.1 + 0.0012);
        scene.cuboid(
            (x - 0.001, x + 0.001),
            ys,
            (z + 0.004, z + CONTAINER - 0.004),
            shade(color, 0.8),
            0.0,
        );
    }
    scene.keep(first);
}

/// Trees at these places, of kinds that go with the form.
pub fn trees(scene: &mut Scene, look: &mut Look, places: &[(f64, f64)], heights: Span) {
    const KINDS: [Tree; 7] = [
        Tree::Oak,
        Tree::Maple,
        Tree::Birch,
        Tree::Autumn,
        Tree::Oak,
        Tree::Blossom,
        Tree::Maple,
    ];
    let form = look.form;
    for (at, &place) in places.iter().enumerate() {
        let height = look.chance.between(heights.0, heights.1);
        let kind = KINDS[(at * 3 + form * 2) % KINDS.len()];
        slim_tree(scene, place, height, kind, 0.85, &mut look.chance);
    }
}

/// A low wall with shrubs and flowers.
pub fn planter(scene: &mut Scene, xs: Span, ys: Span, z: f64, look: &mut Look) {
    const FLOWERS: [Rgb; 3] = [0xf2_a0b5, 0xf6_d35b, 0xff_f3d6];
    scene.cuboid(xs, ys, (z, z + 0.02), 0xb3_ab9cu32, 0.003);
    let (width, depth) = (xs.1 - xs.0, ys.1 - ys.0);
    let count = (width.max(depth) / 0.045).round().max(1.0) as usize;
    for at in 0..count {
        let share = (at as f64 + 0.5) / count as f64;
        let place = if width > depth {
            (xs.0 + width * share, f64::midpoint(ys.0, ys.1))
        } else {
            (f64::midpoint(xs.0, xs.1), ys.0 + depth * share)
        };
        let kind = if at % 2 == 0 { Tree::Maple } else { Tree::Oak };
        let flowers = Some(FLOWERS[(at + look.form) % 3]);
        let first = scene.parts.len();
        shrub(scene, (0.0, 0.0), 0.026, kind, flowers, &mut look.chance);
        scene.place(first, Spot(place.0, place.1, z + 0.012), 0.0, 1.0);
    }
}

/// White lines between places to park, from the west to the east.
pub fn parking_lines(scene: &mut Scene, (from, to): Span, ys: Span, count: usize) {
    for line in 0..=count {
        let x = from + (to - from) * line as f64 / count as f64;
        scene.flat((x - 0.003, x + 0.003), ys, (0.004, 0.0085), 0xf1_eee2u32);
    }
}
