//! Street furniture and small places to play, first modeled for
//! `tools/blender_street_furniture.py` and `tools/blender_pocket_recreation.py`. Here a cell
//! is 64 / 14 wide and fronts face north.

use std::f64::consts::{PI, TAU};

use crate::color::{Rgb, vivid};
use crate::scene::{Dye, Scene, Skin, Spot};

const STEEL: Rgb = 0x5e_6a6f;
const ALLOY: Rgb = 0x9b_a8a8;
const TIRE: Rgb = 0x30_363a;
const WOOD: Rgb = 0x95_7c62;
const STONE: Rgb = 0xa6_a397;
const LIGHT: Rgb = 0xd0_c8b4;
const LEAF: [Rgb; 5] = [0x63_784b, 0x51_6b4f, 0x78_834f, 0x60_775d, 0x76_825f];
const ACCENT: [Rgb; 5] = [0x39_7479, 0x8d_5945, 0x5f_7191, 0xa6_7d4a, 0x54_7758];

/// Builds one of the kits, by the name of its picture.
pub fn kit(scene: &mut Scene, name: &str, style: usize) {
    let mut kit = Kit {
        scene,
        style,
        accent: ACCENT[style % 5],
    };
    kit.scene.dye(Dye::Third, vivid(kit.accent));
    kit.scene.dye(Dye::Second, vivid(WOOD));
    let dye = match name {
        "street_planter_01" => 0,
        "street_recycling_01" => 1,
        _ => 3,
    };
    if name.starts_with("street") {
        let color = kit.colors()[dye];
        kit.scene.dye(Dye::Main, vivid(color));
    }
    match name {
        "street_planter_01" => kit.planter(),
        "street_recycling_01" => kit.recycling(),
        "street_bollard_01" => kit.bollard(),
        "recreation_playground_01" => kit.playground(),
        "recreation_picnic_01" => kit.picnic(),
        "recreation_court_01" => kit.court(),
        "recreation_fitness_01" => kit.fitness(),
        "recreation_bike-parking_01" => kit.bike_parking(),
        "recreation_trailhead_01" => kit.trailhead(),
        "recreation_pocket-park_01" => kit.pocket_park(),
        "recreation_dog-run_01" => kit.dog_run(),
        _ => unreachable!("there is no kit {name}"),
    }
    scene.place(0, Spot(0.0, 0.0, 0.0), -PI / 2.0, 14.0 / 64.0);
}

struct Kit<'a> {
    scene: &'a mut Scene,
    style: usize,
    accent: Rgb,
}

type Triple = (f64, f64, f64);

fn spot((x, y, z): Triple) -> Spot {
    Spot(x, y, z)
}

impl Kit<'_> {
    /// The middle and the size.
    fn block(&mut self, at: Triple, size: Triple, color: Rgb) {
        self.turned_block(at, size, color, 0.0);
    }

    fn turned_block(&mut self, at: Triple, (x, y, z): Triple, color: Rgb, turn: f64) {
        let around = |size: f64| (-size / 2.0, size / 2.0);
        let first = self.scene.parts.len();
        let part = (around(x), around(y), around(z));
        self.scene.cuboid(part.0, part.1, part.2, vivid(color), 0.0);
        self.scene.place(first, spot(at), turn, 1.0);
    }

    fn bar(&mut self, from: Triple, to: Triple, radius: f64, color: Rgb) {
        self.scene
            .rod(spot(from), spot(to), radius, vivid(color), 6);
    }

    /// Rings on top of each other, given by height and radius, with a color between each two.
    fn rings(
        &mut self,
        rings: &[(f64, f64)],
        sides: usize,
        colors: &[Rgb],
        at: (f64, f64),
        turn: f64,
    ) {
        for (step, pair) in rings.windows(2).enumerate() {
            let ring = |(z, radius): (f64, f64)| {
                (0..sides).map(move |side| {
                    let (sine, cosine) = (turn + side as f64 * TAU / sides as f64).sin_cos();
                    Spot(at.0 + cosine * radius, at.1 + sine * radius, z)
                })
            };
            let corners = ring(pair[0]).chain(ring(pair[1])).collect();
            let mut faces: Vec<Vec<_>> = Vec::new();
            for side in 0..sides {
                let next = (side + 1) % sides;
                faces.push(vec![side, next, next + sides, side + sides]);
            }
            if step == 0 {
                faces.push((0..sides).rev().collect());
            }
            if step + 2 == rings.len() {
                faces.push((sides..2 * sides).collect());
            }
            let color = colors[step.min(colors.len() - 1)];
            self.scene
                .add(corners, faces, Skin::Plain(vivid(color).into()));
        }
    }

    fn furniture(&self) -> (f64, usize, f64) {
        let size = [0.88, 1.0, 0.94, 1.07, 1.13, 0.97, 1.19, 1.04, 0.91, 1.10][self.style];
        let sides = 4 + self.style % 3 * 2;
        (size, sides, if sides == 4 { PI / 4.0 } else { PI / 8.0 })
    }

    fn colors(&self) -> [Rgb; 4] {
        const COLORS: [[Rgb; 4]; 10] = [
            [0xa0_9d90, 0x4d_765f, 0x62_6970, 0xbc_a672],
            [0xb0_a995, 0x3b_6d75, 0x77_7c80, 0xae_bb9a],
            [0x9e_9083, 0x62_7783, 0x55_5b61, 0xd2_b980],
            [0x97_9b96, 0x75_785c, 0x83_898b, 0xad_bdc2],
            [0xb6_b0a9, 0x41_6b65, 0x74_716b, 0xc7_b18a],
            [0xb4_a28e, 0x58_6c74, 0x68_7076, 0x9f_aeab],
            [0x89_8d89, 0x51_6058, 0x58_5f61, 0xcb_bb92],
            [0xa5_9786, 0x4e_6e7c, 0x7d_807d, 0xb5_aa91],
            [0xa2_aaa7, 0x63_7661, 0x74_7c86, 0xd0_c4a2],
            [0xc3_b7a6, 0x46_636f, 0x65_6864, 0xaa_b9a8],
        ];
        COLORS[self.style]
    }

    fn planter(&mut self) {
        const LEAVES: [Rgb; 10] = [
            0x66_7b48, 0x57_8062, 0x75_8c53, 0x8b_904d, 0x53_6d4f, 0x85_8851, 0x47_7361, 0x6e_8858,
            0x73_824b, 0x77_8e68,
        ];
        let ((size, sides, turn), [stone, _, metal, _]) = (self.furniture(), self.colors());
        let taller = 0.035 * (self.style % 4) as f64;
        let rings = [
            (0.0, 0.53),
            (0.07, 0.58),
            (0.44 + taller, 0.7),
            (0.54 + taller, 0.72),
            (0.55 + taller, 0.58),
        ];
        let rings = rings.map(|(z, radius)| (z, radius * size));
        self.rings(
            &rings,
            sides,
            &[metal, stone, stone, stone],
            (0.0, 0.0),
            turn,
        );
        // The earth.
        let earth = [(0.55 + taller, 0.56 * size), (0.556 + taller, 0.56 * size)];
        self.rings(&earth, sides, &[0x66_5142], (0.0, 0.0), turn);
        let z = 0.55 + taller;
        for at in 0..5 {
            let angle = at as f64 * TAU / 5.0;
            let reach = if at == 0 { 0.0 } else { 0.23 * size };
            let top = z + 0.34 + 0.08 * ((self.style + at) % 4) as f64;
            let rings = [(z, 0.09), (z + 0.2, 0.21 * size), (top, 0.025)];
            let leaves = [LEAVES[self.style], LEAVES[(self.style + at + 2) % 10]];
            let place = (reach * angle.cos(), reach * angle.sin());
            self.rings(&rings, 5, &leaves, place, angle);
        }
    }

    fn recycling(&mut self) {
        let ((size, sides, turn), [_, enamel, metal, accent]) = (self.furniture(), self.colors());
        let (sides, z) = (sides.max(8), 0.94 + 0.055 * (self.style % 5) as f64);
        let rings = [
            (0.0, 0.275),
            (0.07, 0.32),
            (0.17, 0.36),
            (z - 0.1, 0.36),
            (z, 0.39),
            (z + 0.04, 0.32),
        ];
        let rings = rings.map(|(z, radius)| (z, radius * size));
        let colors = [metal, metal, enamel, accent, metal];
        self.rings(&rings, sides, &colors, (0.0, 0.0), turn);
        let intake = [(z + 0.038, 0.19 * size), (z + 0.044, 0.19 * size)];
        self.rings(&intake, sides, &[0x27_302e], (0.0, 0.0), turn);
        for rib in 0..8 {
            let angle = f64::from(rib) * TAU / 8.0;
            let reach = 0.355 * size;
            let place = (reach * angle.cos(), reach * angle.sin());
            self.rings(&[(0.23, 0.018), (0.8, 0.018)], 4, &[metal], place, angle);
        }
    }

    fn bollard(&mut self) {
        let ((size, sides, turn), [stone, _, metal, accent]) = (self.furniture(), self.colors());
        let z = 0.8 + 0.075 * (self.style % 5) as f64;
        let rings = [
            (0.0, 0.26),
            (0.065, 0.28),
            (0.1, 0.24),
            (z - 0.18, 0.14),
            (z - 0.1, 0.14),
            (z, 0.12),
            (z + 0.038, 0.066),
        ];
        let rings = rings.map(|(z, radius)| (z, radius * size));
        let colors = [stone, stone, metal, accent, metal];
        self.rings(&rings, sides.max(6), &colors, (0.0, 0.0), turn);
    }

    fn base(&mut self, colors: [Rgb; 5], (x, y): (f64, f64)) {
        self.block((0.0, 0.0, 0.025), (x, y, 0.05), STONE);
        let color = colors[self.style];
        self.block((0.0, 0.0, 0.061), (x - 0.11, y - 0.11, 0.032), color);
    }

    fn bench(&mut self, x: f64, y: f64, style: usize) {
        for x in [x - 0.3, x + 0.3] {
            self.bar((x, y, 0.06), (x, y, 0.25), 0.036, STEEL);
            self.bar((x, y - 0.127, 0.22), (x, y - 0.17, 0.43), 0.027, STEEL);
        }
        for dy in [-0.07, 0.0, 0.07] {
            self.block((x, y + dy, 0.245), (0.82, 0.066, 0.045), WOOD);
        }
        if style != 1 && style != 4 {
            self.block((x, y - 0.166, 0.39), (0.82, 0.045, 0.1), WOOD);
        }
    }

    fn planting(&mut self, x: f64, y: f64, style: usize) {
        self.turned_block((x, y, 0.17), (0.39, 0.39, 0.24), STONE, PI / 4.0);
        for (at, (dx, dy)) in [(0.0, 0.0), (0.12, 0.04), (-0.09, -0.06)]
            .into_iter()
            .enumerate()
        {
            let (x, y) = (x + dx, y + dy);
            let top = 0.4 + 0.035 * at as f64;
            self.bar((x, y, 0.27), (x, y, top), 0.12, LEAF[(style + at) % 5]);
        }
    }

    fn playground(&mut self) {
        let step = self.style as f64;
        self.base(
            [0xb6_9b76, 0xa8_8a74, 0xaa_8062, 0x89_917a, 0xa5_8776],
            (2.45, 2.15),
        );
        let z = 0.8 + 0.07 * step;
        for x in [-0.58, 0.08] {
            for y in [-0.53, 0.03] {
                self.bar((x, y, 0.07), (x, y, z + 0.43), 0.044, STEEL);
            }
        }
        self.block((-0.25, -0.25, z), (0.76, 0.69, 0.076), WOOD);
        let turn = (self.style % 2) as f64 * 0.09;
        let roof = (-0.25, -0.25, z + 0.46);
        self.turned_block(roof, (0.86, 0.77, 0.065), self.accent, turn);
        for tread in 0..4 + self.style % 2 {
            let tread = tread as f64;
            let at = (-0.72 - 0.065 * tread, -0.23, z - 0.14 * tread);
            self.block(at, (0.19, 0.36, 0.036), ALLOY);
        }
        // The slide and its rails.
        let (top, end) = (Spot(0.05, 0.08, z + 0.04), Spot(0.83, 0.48, 0.17));
        let way = end - top;
        let side = Spot(-way.1, way.0, 0.0).unit() * 0.17;
        let chute = [top - side, end - side, end + side, top + side];
        let chute = chute.map(|it| it - Spot(0.0, 0.0, 0.036));
        self.scene.slab(&chute, 0.036, vivid(ALLOY));
        for side in [side, side * -1.0] {
            let color = vivid(self.accent);
            self.scene.rod(top + side, end + side, 0.036, color, 6);
        }
        self.planting(-0.79, 0.64, self.style);
    }

    fn picnic(&mut self) {
        self.base(
            [0xa2_9f88, 0x9e_998a, 0xa2_a497, 0x9c_9e87, 0xb0_a48b],
            (2.45, 2.15),
        );
        for x in [-0.37, 0.37] {
            for y in [-0.25, 0.2] {
                self.bar((x, y, 0.07), (x, y * 0.3, 0.51), 0.04, STEEL);
            }
        }
        for y in [-0.23, -0.115, 0.0, 0.115, 0.23] {
            self.block((0.0, y, 0.515), (1.12, 0.108, 0.045), WOOD);
        }
        for y in [-0.49, 0.47] {
            self.bench(0.0, y, 1);
        }
        for x in [-0.87, 0.87] {
            self.planting(x, -0.5, self.style);
        }
        if self.style.is_multiple_of(2) {
            self.bar((0.0, 0.0, 0.52), (0.0, 0.0, 1.31), 0.036, STEEL);
            let sides = if self.style == 4 { 6 } else { 8 };
            let rim = |at: usize| {
                let (sine, cosine) = (at as f64 * TAU / sides as f64).sin_cos();
                Spot(0.62 * cosine, 0.62 * sine, 1.17)
            };
            for at in 0..sides {
                let panel = [rim(at), rim(at + 1), Spot(0.0, 0.0, 1.42)];
                let color = if at % 2 == 1 { self.accent } else { LIGHT };
                self.scene.slab(&panel, 0.01, vivid(color));
            }
        }
    }

    fn court(&mut self) {
        self.base(
            [0x88_7662, 0x68_7c76, 0x7a_8e72, 0x94_887b, 0x71_848e],
            (2.55, 2.28),
        );
        for y in [-0.96, 0.96] {
            self.block((0.0, y, 0.083), (2.28, 0.042, 0.008), LIGHT);
        }
        for x in [-1.14, 0.0, 1.14] {
            self.block((x, 0.0, 0.083), (0.038, 1.92, 0.008), LIGHT);
        }
        for x in [-0.8, 0.8] {
            self.block((x, 0.0, 0.083), (0.035, 0.86, 0.008), LIGHT);
        }
        if self.style % 2 == 1 {
            for y in [-0.96, 0.96] {
                self.bar((0.0, y, 0.07), (0.0, y, 0.5), 0.041, STEEL);
            }
            for z in [0.24, 0.35, 0.48] {
                self.bar((0.0, -0.94, z), (0.0, 0.94, z), 0.018, LIGHT);
            }
            for tie in 0..9 {
                let y = -0.92 + f64::from(tie) * 0.23;
                self.bar((0.0, y, 0.23), (0.0, y, 0.48), 0.013, ALLOY);
            }
        } else {
            let x = -0.98;
            self.bar((x, 0.0, 0.07), (x, 0.0, 1.22), 0.055, STEEL);
            self.block((x + 0.07, 0.0, 1.13), (0.056, 0.52, 0.31), LIGHT);
            let rim = |at: i32| {
                let (sine, cosine) = (f64::from(at) * TAU / 8.0).sin_cos();
                (x + 0.24 + 0.14 * cosine, 0.14 * sine, 0.99)
            };
            for at in 0..8 {
                self.bar(rim(at), rim(at + 1), 0.026, self.accent);
            }
        }
    }

    fn fitness(&mut self) {
        let step = self.style as f64;
        self.base(
            [0x77_7774, 0x8a_897c, 0x74_7f71, 0x83_756c, 0x70_7c80],
            (2.45, 2.15),
        );
        for (x, z) in [(-0.73, 0.94 + step * 0.05), (0.34, 1.16 + step * 0.03)] {
            for y in [-0.58, 0.21] {
                self.bar((x, y, 0.07), (x, y, z + 0.035), 0.056, self.accent);
            }
            self.bar((x, -0.58, z), (x, 0.21, z), 0.039, ALLOY);
        }
        for x in [-0.48, 0.46] {
            self.bar((x, 0.61, 0.07), (x, 0.61, 0.42), 0.037, STEEL);
        }
        self.bar((-0.58, 0.61, 0.42), (0.61, 0.61, 0.42), 0.047, WOOD);
        self.bench(0.79, 0.08, self.style);
    }

    fn bike_parking(&mut self) {
        let style = self.style;
        self.base(
            [0xaa_a79a, 0x9c_9b93, 0xa6_a698, 0x9d_9d9a, 0xa6_a18e],
            (2.45, 2.15),
        );
        for at in 0..2 + style % 2 {
            let y = -0.65 + at as f64 * 0.59;
            self.bar((-0.14, y, 0.08), (-0.14, y, 0.57), 0.038, ALLOY);
            self.bar((-0.14, y, 0.57), (0.22, y, 0.57), 0.038, ALLOY);
            self.bar((0.22, y, 0.57), (0.22, y, 0.08), 0.038, ALLOY);
            if at != 1 || [1, 3, 4].contains(&style) {
                let x = -0.36 + 0.28 * at as f64;
                let look = (style + at) % 5;
                self.bicycle(x, y + 0.15, ACCENT[look], look);
            }
        }
        if style == 2 || style == 4 {
            for x in [-1.03, 1.03] {
                for y in [-0.79, 0.78] {
                    self.bar((x, y, 0.08), (x, y, 1.03), 0.039, STEEL);
                }
            }
            self.block((0.0, -0.53, 1.03), (2.18, 0.63, 0.052), self.accent);
        }
    }

    fn wheel(&mut self, x: f64, y: f64, z: f64, radius: f64) {
        const STEPS: usize = 14;
        let rim = |at: usize, by: f64| {
            let (sine, cosine) = (at as f64 * TAU / STEPS as f64).sin_cos();
            (x + by * cosine, y, z + by * sine)
        };
        for at in 0..STEPS {
            self.bar(rim(at, radius), rim(at + 1, radius), 0.032, TIRE);
        }
        for spoke in 0..3 {
            let across = |turn: f64| {
                let (sine, cosine) = (f64::from(spoke) * PI / 3.0 + turn).sin_cos();
                (x + radius * 0.88 * cosine, y, z + radius * 0.88 * sine)
            };
            self.bar(across(0.0), across(PI), 0.012, ALLOY);
        }
    }

    fn bicycle(&mut self, x: f64, y: f64, color: Rgb, model: usize) {
        let radius = 0.195 + 0.009 * (model % 3) as f64;
        let (rear, front) = (x - 0.345, x + 0.345);
        let hub = radius + 0.045;
        for x in [rear, front] {
            self.wheel(x, y, hub, radius);
        }
        let (crank, seat, fork) = (
            (x - 0.12, y, 0.21),
            (x - 0.225, y, 0.53),
            (x + 0.218, y, 0.515),
        );
        let top = if model == 1 || model == 4 {
            0.48
        } else {
            0.544
        };
        for (from, to) in [
            ((rear, y, hub), crank),
            ((rear, y, hub), seat),
            (crank, seat),
            ((seat.0, y, top), fork),
            (crank, fork),
            (fork, (front, y, hub)),
            (fork, (x + 0.21, y, 0.63)),
        ] {
            self.bar(from, to, 0.023, color);
        }
        self.block((seat.0 - 0.02, y, 0.563), (0.16, 0.1, 0.043), TIRE);
        self.bar(
            (x + 0.21, y - 0.1, 0.63),
            (x + 0.21, y + 0.1, 0.63),
            0.023,
            STEEL,
        );
        self.bar(
            (crank.0, y - 0.08, 0.21),
            (crank.0, y + 0.08, 0.21),
            0.029,
            STEEL,
        );
        if model == 2 || model == 4 {
            self.block((rear + 0.03, y, 0.46), (0.3, 0.165, 0.027), STEEL);
        } else if model == 3 {
            self.block((front - 0.015, y, 0.48), (0.2, 0.17, 0.13), WOOD);
        }
    }

    fn trailhead(&mut self) {
        let style = self.style;
        self.base(
            [0x9c_8e72, 0xa8_9e85, 0x92_9e83, 0xa6_9d83, 0x95_9985],
            (2.45, 2.15),
        );
        for x in [-0.93, -0.35] {
            self.bar((x, -0.47, 0.07), (x, -0.47, 1.12), 0.062, WOOD);
        }
        self.block((-0.64, -0.45, 0.86), (0.65, 0.082, 0.43), self.accent);
        self.block((-0.64, -0.402, 0.86), (0.54, 0.021, 0.32), LIGHT);
        for stripe in 0..3 {
            let step = stripe as f64;
            let at = (-0.67 + 0.07 * step, -0.389, 0.8 + 0.059 * step);
            self.block(at, (0.25, 0.015, 0.026), LEAF[(style + stripe) % 5]);
        }
        self.block((-0.64, -0.45, 1.17), (0.77, 0.4, 0.062), STEEL);
        self.bench(0.33, 0.5, style);
        self.planting(0.79, -0.42, style);
        if style % 2 == 1 {
            self.bicycle(0.35, 0.0, ACCENT[(style + 1) % 5], style);
        }
    }

    fn park_tree(&mut self, x: f64, y: f64, style: usize) {
        let height = 0.75 + style as f64 * 0.075;
        self.bar((x, y, 0.075), (x, y, height + 0.25), 0.065, 0x66_5744);
        for at in 0..5 {
            let angle = at as f64 * TAU / 5.0;
            let (dx, dy) = (0.25 * angle.cos(), 0.25 * angle.sin());
            let top = (x + dx, y + dy, height + 0.1 * (at % 3) as f64);
            self.bar((x, y, height * 0.67), top, 0.033, 0x70_5c46);
            let rings = [(0.0, 0.12), (0.15, 0.3), (0.3, 0.19), (0.45, 0.025)];
            let rings = rings.map(|(z, radius)| (top.2 + z, radius));
            self.rings(&rings, 6, &[LEAF[(style + at) % 5]], (top.0, top.1), angle);
        }
    }

    fn pocket_park(&mut self) {
        let (style, step) = (self.style, self.style as f64);
        self.base(LEAF, (2.56, 2.3));
        let path = (0.0, -0.12 + 0.07 * step, 0.084);
        self.block(path, (2.42, 0.425, 0.018), 0xb3_a895);
        let walk = (0.51 - 0.29 * step, 0.46, 0.082);
        self.block(walk, (0.32, 1.22, 0.016), 0xb0_a691);
        self.park_tree(-0.75, -0.6, style);
        self.bench(0.47, -0.52, style);
        if style % 2 == 1 {
            self.park_tree(0.79, 0.63, (style + 1) % 5);
        } else {
            self.planting(0.78, 0.61, (style + 1) % 5);
        }
        self.planting(-0.77, 0.58, style);
    }

    fn dog_run(&mut self) {
        self.base(
            [0xa2_8e6f, 0x9e_8b70, 0xa1_9378, 0x8b_9276, 0xa8_977e],
            (2.45, 2.15),
        );
        for x in [-1.1, 1.1] {
            for y in [-0.96, 0.0, 0.96] {
                self.bar((x, y, 0.07), (x, y, 0.43), 0.035, STEEL);
            }
            for z in [0.22, 0.405] {
                self.bar((x, -0.96, z), (x, 0.96, z), 0.021, ALLOY);
            }
        }
        for x in [-0.55, 0.0, 0.55] {
            self.bar((x, -0.96, 0.07), (x, -0.96, 0.43), 0.033, STEEL);
        }
        for z in [0.22, 0.405] {
            self.bar((-1.1, -0.96, z), (1.1, -0.96, z), 0.021, ALLOY);
        }
        // Open in the middle of the front.
        for x in [-0.52, 0.52_f64] {
            self.bar((x, 0.96, 0.07), (x, 0.96, 0.43), 0.031, STEEL);
            let corner = (1.1_f64.copysign(x), 0.96, 0.39);
            self.bar((x, 0.96, 0.39), corner, 0.022, ALLOY);
        }
        let x = 0.13 - 0.11 * self.style as f64;
        self.block((x, 0.15, 0.34), (0.67, 0.41, 0.085), WOOD);
        for y in [-0.025, 0.32] {
            self.bar((x, y, 0.07), (x, y, 0.32), 0.039, STEEL);
        }
        for pole in 0..4 {
            let x = -0.75 + f64::from(pole) * 0.39;
            self.bar((x, -0.43, 0.07), (x, -0.43, 0.36), 0.036, self.accent);
        }
    }
}
