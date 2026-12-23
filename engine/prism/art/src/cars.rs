//! Cars, which head east.

use crate::color::Finish::{Glass, Glow, Metal, Satin};
use crate::color::{Paint, Rgb};
use crate::scene::{Scene, Skin, Spot};

pub const PAINTS: [Rgb; 10] = [
    0xf3_f3ef, 0xc8_392f, 0x2f_6fb0, 0xe9_b93a, 0x9a_a4ab, 0x3b_8f7a, 0x22_282e, 0xe0_6b2c,
    0x7f_b4d8, 0x7a_2f43,
];

/// Where it is along the car, half the width below and above, and the heights of both.
pub type Section = (f64, f64, f64, f64, f64);

/// A body through sections of it, from the back to the front.
pub fn body(scene: &mut Scene, sections: &[Section], paint: Paint, bevel: f64) {
    let corners = sections.iter().flat_map(|&(x, low, high, z0, z1)| {
        [(-low, z0), (low, z0), (high, z1), (-high, z1)].map(|(y, z)| Spot(x, y, z))
    });
    let last = (sections.len() - 1) * 4;
    let mut faces = vec![vec![3, 2, 1, 0], (last..last + 4).collect()];
    for at in (0..last).step_by(4) {
        for side in 0..4 {
            let next = (side + 1) % 4;
            faces.push(vec![at + side, at + next, at + next + 4, at + side + 4]);
        }
    }
    scene
        .add(corners.collect(), faces, Skin::Plain(paint))
        .bevel = bevel;
}

#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub is_tall: bool,
    pub color: Rgb,
    pub style: usize,
}

impl Car {
    /// Cars on streets have size 1, and those in yards are smaller, as those are cramped.
    pub fn park(self, scene: &mut Scene, (x, y): (f64, f64), turn: f64, size: f64) {
        let first = scene.parts.len();
        self.build(scene);
        let z = if size < 1.0 { 0.003 } else { 0.0 };
        scene.place(first, Spot(x, y, z), turn, size);
    }

    fn build(self, scene: &mut Scene) {
        const SILL: f64 = 0.028;
        const DARK: Rgb = 0x23_272b;
        let Self { is_tall, style, .. } = self;
        let paint = Satin.on(self.color);
        let (length, half) = if is_tall { (0.205, 0.094) } else { (0.2, 0.09) };
        let length = length * (1.0 + 0.018 * (style % 3) as f64);
        let (belt, roof) = if is_tall {
            (0.093, 0.158)
        } else {
            (0.078, 0.13)
        };
        let hull = [
            (-1.0, 0.88, 0.82, SILL + 0.008, belt * 0.9),
            (-0.93, 1.0, 0.95, SILL, belt),
            (0.42, 1.0, 0.95, SILL, belt),
            (0.9, 0.97, 0.86, SILL, belt * 0.8),
            (1.0, 0.84, 0.76, SILL + 0.008, belt * 0.68),
        ];
        let sized = |(x, low, high, z0, z1): Section| (x * length, low * half, high * half, z0, z1);
        body(scene, &hull.map(sized), paint, 0.009);
        let back = match (is_tall, style % 2) {
            (true, _) => -0.86,
            (false, 1) => -0.7,
            (false, _) => -0.62,
        };
        // Windows all around, and then a painted roof on them.
        let cabin = [
            (back, 0.92, 0.74, belt - 0.004, belt + 0.002),
            (back + 0.17, 0.93, 0.73, belt - 0.004, roof - 0.004),
            (0.1, 0.93, 0.73, belt - 0.004, roof - 0.004),
            (0.44, 0.92, 0.76, belt - 0.004, belt + 0.002),
        ];
        body(scene, &cabin.map(sized), Glass.on(0x2f_4452), 0.003);
        let along = |from: f64, to: f64| (length * from, length * to);
        let across = |at: f64| (-half * at, half * at);
        scene.cuboid(
            along(back + 0.15, 0.12),
            across(0.76),
            (roof - 0.007, roof),
            paint,
            0.004,
        );
        for at in [-0.27, 0.0] {
            if at > back + 0.1 {
                let post = (length * at - 0.004, length * at + 0.004);
                scene.cuboid(post, across(0.86), (belt - 0.002, roof - 0.004), paint, 0.0);
            }
        }
        for side in [-1.0, 1.0] {
            let at = |x: f64, y: f64, z: f64| Spot(length * x, side * y, z);
            if is_tall {
                let (y, z) = (half * 0.62, roof + 0.006);
                scene.rod(at(-0.62, y, z), at(0.02, y, z), 0.003, 0xc4_c9cb, 6);
            }
            for x in [-0.6, 0.6] {
                let wheel = |y: f64| at(x, half + y, 0.031);
                scene.rod(wheel(-0.024), wheel(0.004), 0.031, DARK, 14);
                scene.rod(wheel(0.003), wheel(0.006), 0.017, Metal.on(0xcf_d4d6), 10);
            }
            let around = |y: f64, by: f64| (side * half * y - by, side * half * y + by);
            let lamp = Glow.on(0xff_f6d8);
            let zs = (belt * 0.5, belt * 0.66);
            scene.cuboid(along(0.95, 1.006), around(0.58, 0.015), zs, lamp, 0.002);
            let (lamp, zs) = (Glow.on(0xd8_281e), (belt * 0.58, belt * 0.78));
            scene.cuboid(along(-1.006, -0.96), around(0.62, 0.014), zs, lamp, 0.002);
            let mirror = (belt, belt + 0.014);
            scene.cuboid(along(0.3, 0.36), around(1.0, 0.009), mirror, paint, 0.002);
        }
        let grille = (SILL + 0.01, belt * 0.5);
        scene.cuboid(along(0.97, 1.01), across(0.36), grille, DARK, 0.002);
        let plate = (SILL + 0.012, belt * 0.46);
        scene.cuboid(along(-1.012, -0.97), across(0.25), plate, 0xf1_efe6u32, 0.0);
    }
}

/// A car on the streets.
pub fn on_street(scene: &mut Scene, is_tall: bool, style: usize) {
    let color = PAINTS[(style * 3 + if is_tall { 4 } else { 0 }) % 10];
    let car = Car {
        is_tall,
        color,
        style,
    };
    car.park(scene, (0.0, 0.0), 0.0, 1.0);
}
