//! Vehicles on the streets, which head east. Their paint is dyed on the map.

use crate::cars::{Section, body};
use crate::color::Finish::{Glass, Glow, Metal, Satin};
use crate::color::{Paint, Rgb, shade};
use crate::scene::{MAIN, SECOND, Scene, Span, Spot, THIRD, WHITE};

const DARK: Rgb = 0x23_272b;
const RUBBER: Rgb = 0x26_2a2d;
const PANE: Paint = Glass.on(0x2f_4452);
const STEEL: Paint = Metal.on(0xc4_c9cb);
const SILL: f64 = 0.026;

fn wheels(scene: &mut Scene, places: &[f64], half: f64, radius: f64) {
    for &x in places {
        for side in [-1.0, 1.0] {
            let at = |y: f64| Spot(x, side * (half + y), radius);
            scene.rod(at(-0.024), at(0.004), radius, RUBBER, 16);
            scene.rod(at(0.003), at(0.006), radius * 0.56, Metal.on(0xcf_d4d6), 10);
        }
    }
}

/// Two lamps at one end, `out` is 1 for the front.
fn lamps(scene: &mut Scene, x: f64, half: f64, zs: Span, is_front: bool) {
    let color = if is_front { 0xff_f6d8 } else { 0xd8_281e };
    let xs = if is_front {
        (x - 0.008, x + 0.003)
    } else {
        (x - 0.003, x + 0.008)
    };
    for side in [-1.0, 1.0] {
        let y = side * half * 0.7;
        scene.cuboid(xs, (y - 0.015, y + 0.015), zs, Glow.on(color), 0.002);
    }
}

/// The shape of a private car, with places along it as shares of half its length.
#[derive(Clone, Copy)]
struct Shape {
    length: f64,
    half: f64,
    belt: f64,
    roof: f64,
    /// The rear window from below to above, and then the windshield from above to below.
    cabin: [f64; 4],
    /// How high the hood ends, as a share of the belt.
    nose: f64,
}

const fn shape(size: [f64; 4], cabin: [f64; 4], nose: f64) -> Shape {
    let [length, half, belt, roof] = size;
    Shape {
        length,
        half,
        belt,
        roof,
        cabin,
        nose,
    }
}

fn shape_of(name: &str) -> Shape {
    match name {
        "hatchback" => shape(
            [0.172, 0.088, 0.082, 0.143],
            [-0.95, -0.78, 0.12, 0.5],
            0.74,
        ),
        "sedan" => shape([0.206, 0.09, 0.079, 0.134], [-0.66, -0.42, 0.1, 0.44], 0.7),
        "coupe" => shape(
            [0.196, 0.091, 0.075, 0.122],
            [-0.84, -0.3, 0.04, 0.42],
            0.68,
        ),
        "estate" => shape([0.21, 0.09, 0.08, 0.14], [-0.97, -0.86, 0.1, 0.44], 0.7),
        "suv" => shape(
            [0.206, 0.096, 0.095, 0.162],
            [-0.96, -0.84, 0.12, 0.44],
            0.82,
        ),
        "crossover" => shape([0.19, 0.093, 0.089, 0.15], [-0.94, -0.62, 0.12, 0.5], 0.76),
        "minivan" => shape([0.208, 0.095, 0.088, 0.163], [-0.98, -0.9, 0.3, 0.7], 0.72),
        "pickup" => shape([0.218, 0.095, 0.09, 0.156], [-0.2, -0.14, 0.16, 0.44], 0.86),
        "convertible" => shape([0.196, 0.09, 0.074, 0.115], [-0.5, -0.4, 0.06, 0.36], 0.7),
        "sports" => shape([0.2, 0.095, 0.064, 0.107], [-0.8, -0.14, 0.02, 0.44], 0.56),
        "city" => shape([0.136, 0.083, 0.084, 0.15], [-0.95, -0.82, 0.28, 0.7], 0.8),
        "van" => shape([0.212, 0.097, 0.1, 0.186], [-0.99, -0.97, 0.46, 0.76], 0.76),
        "jeep" => shape(
            [0.178, 0.093, 0.094, 0.163],
            [-0.94, -0.92, 0.18, 0.28],
            0.94,
        ),
        "classic" => shape([0.2, 0.09, 0.08, 0.14], [-0.6, -0.4, 0.06, 0.34], 0.84),
        _ => unreachable!("there is no car {name}"),
    }
}

pub fn car(scene: &mut Scene, name: &str) {
    let Shape {
        length,
        half,
        belt,
        roof,
        cabin,
        nose,
    } = shape_of(name);
    let paint = Satin.on(MAIN);
    let is_open = name == "convertible";
    let hull = [
        (-1.0, 0.88, 0.82, SILL + 0.008, belt * 0.9),
        (-0.93, 1.0, 0.95, SILL, belt),
        (cabin[3] - 0.03, 1.0, 0.95, SILL, belt),
        (0.9, 0.97, 0.86, SILL, belt * (0.35 + 0.65 * nose)),
        (1.0, 0.84, 0.76, SILL + 0.008, belt * nose * 0.9),
    ];
    let sized = |(x, low, high, z0, z1): Section| (x * length, low * half, high * half, z0, z1);
    body(scene, &hull.map(sized), paint, 0.009);
    let along = |from: f64, to: f64| (length * from, length * to);
    let across = |at: f64| (-half * at, half * at);
    let [rear, back, front, hood] = cabin;
    let top = if name == "van" || name == "minivan" {
        0.8
    } else {
        0.73
    };
    if is_open {
        let inside = (belt - 0.004, belt + 0.001);
        scene.cuboid(along(rear, front + 0.1), across(0.8), inside, DARK, 0.0);
        for (x, y) in [(-0.3, -0.42), (-0.3, 0.42), (0.0, -0.42), (0.0, 0.42)] {
            let seat = (half * (y - 0.27), half * (y + 0.27));
            let zs = (belt - 0.002, belt + 0.024);
            scene.cuboid(along(x - 0.1, x), seat, zs, 0xb0_7a4eu32, 0.005);
        }
        let shield = [
            Spot(length * hood, -half * 0.8, belt),
            Spot(length * hood, half * 0.8, belt),
            Spot(length * front, half * 0.7, roof),
            Spot(length * front, -half * 0.7, roof),
        ];
        scene.slab(&shield, 0.003, PANE);
        let bar = |y: f64| Spot(length * front, half * y, roof);
        scene.rod(bar(-0.7), bar(0.7), 0.003, paint, 6);
    } else {
        let windows = [
            (rear, 0.92, top + 0.01, belt - 0.004, belt + 0.002),
            (back, 0.93, top, belt - 0.004, roof - 0.004),
            (front, 0.93, top, belt - 0.004, roof - 0.004),
            (hood, 0.92, top + 0.03, belt - 0.004, belt + 0.002),
        ];
        body(scene, &windows.map(sized), PANE, 0.003);
        let cover = if matches!(name, "city" | "classic") {
            Satin.on(SECOND)
        } else {
            paint
        };
        let zs = (roof - 0.007, roof);
        scene.cuboid(
            along(back - 0.03, front + 0.03),
            across(top + 0.03),
            zs,
            cover,
            0.004,
        );
        // Posts between windows. Vans have none, but walls.
        if name == "van" {
            let zs = (belt - 0.003, roof - 0.003);
            scene.cuboid(along(-0.985, 0.12), across(0.9), zs, paint, 0.005);
            let stripe = (belt * 0.72, belt * 0.92);
            scene.cuboid(
                along(-0.9, 0.6),
                across(1.006),
                stripe,
                Satin.on(SECOND),
                0.0,
            );
        } else {
            let posts: &[f64] = match name {
                "estate" | "suv" | "minivan" => &[-0.62, -0.22, 0.1],
                "pickup" => &[-0.14],
                _ => &[-0.27, 0.04],
            };
            for &at in posts.iter().filter(|&&at| at > back + 0.05) {
                let xs = (length * at - 0.004, length * at + 0.004);
                scene.cuboid(xs, across(0.86), (belt - 0.002, roof - 0.004), paint, 0.0);
            }
        }
    }
    match name {
        "pickup" => {
            let bed = (belt - 0.012, belt + 0.001);
            scene.cuboid(along(-0.9, -0.24), across(0.78), bed, DARK, 0.0);
            for side in [-1.0, 1.0] {
                let ys = (half * side * 0.87 - 0.005, half * side * 0.87 + 0.005);
                scene.cuboid(
                    along(-0.94, -0.2),
                    ys,
                    (belt - 0.01, belt + 0.013),
                    paint,
                    0.002,
                );
            }
            let load = (belt - 0.002, belt + 0.028);
            scene.cuboid(along(-0.75, -0.45), across(0.4), load, 0xb0_8a5cu32, 0.003);
        }
        "sports" => {
            let wing = (belt + 0.022, belt + 0.028);
            scene.cuboid(
                along(-1.0, -0.84),
                across(0.9),
                wing,
                Satin.on(SECOND),
                0.002,
            );
            for side in [-0.5, 0.5] {
                let ys = (half * side - 0.003, half * side + 0.003);
                scene.cuboid(
                    along(-0.94, -0.9),
                    ys,
                    (belt - 0.004, belt + 0.024),
                    DARK,
                    0.0,
                );
            }
            for y in [-0.2, 0.2] {
                let ys = (half * y - 0.008, half * y + 0.008);
                let zs = (roof - 0.004, roof + 0.001);
                scene.cuboid(along(-0.16, 0.05), ys, zs, Satin.on(SECOND), 0.0);
            }
        }
        "jeep" => {
            let at = |x: f64| Spot(-length - x, 0.0, belt * 0.85);
            scene.rod(at(-0.004), at(0.016), 0.034, RUBBER, 16);
            scene.rod(at(0.014), at(0.018), 0.018, STEEL, 10);
            let zs = (SILL, SILL + 0.018);
            scene.cuboid(along(0.98, 1.05), across(0.9), zs, STEEL, 0.003);
        }
        "classic" => {
            for (from, to) in [(0.99, 1.04), (-1.04, -0.99)] {
                scene.cuboid(along(from, to), across(0.94), (0.034, 0.045), STEEL, 0.004);
            }
            let line = (belt * 0.66, belt * 0.72);
            scene.cuboid(along(-0.9, 0.86), across(1.0), line, STEEL, 0.0);
        }
        "estate" | "suv" => {
            for side in [-1.0, 1.0] {
                let at = |x: f64| Spot(length * x, side * half * 0.62, roof + 0.007);
                scene.rod(at(-0.76), at(0.02), 0.003, STEEL, 6);
            }
            if name == "estate" {
                let zs = (roof + 0.008, roof + 0.033);
                scene.cuboid(along(-0.7, -0.1), across(0.5), zs, 0x3a_4248u32, 0.008);
            }
        }
        _ => {}
    }
    let radius = match name {
        "suv" | "jeep" | "pickup" => 0.036,
        "city" => 0.027,
        _ => 0.031,
    };
    wheels(scene, &[-0.62 * length, 0.62 * length], half, radius);
    lamps(
        scene,
        length,
        half,
        (belt * nose * 0.5, belt * nose * 0.72),
        true,
    );
    lamps(scene, -length, half, (belt * 0.58, belt * 0.78), false);
    let grille = (SILL + 0.008, belt * nose * 0.46);
    scene.cuboid(along(0.98, 1.01), across(0.4), grille, DARK, 0.002);
    let plate = (SILL + 0.012, belt * 0.46);
    scene.cuboid(along(-1.012, -0.97), across(0.25), plate, 0xf1_efe6u32, 0.0);
    for side in [-1.0, 1.0] {
        let ys = (side * half - 0.009, side * half + 0.009);
        let xs = along(hood - 0.12, hood - 0.06);
        scene.cuboid(xs, ys, (belt, belt + 0.014), paint, 0.002);
    }
}

/// The cab of a truck, from its rear wall on.
fn cab(scene: &mut Scene, (from, to): Span, half: f64, high: f64, paint: Paint) {
    let belt = high * 0.55;
    let hull = [
        (from, half, half * 0.98, SILL, high),
        (to - 0.03, half, half * 0.96, SILL, high),
        (to - 0.004, half, half * 0.97, SILL, belt),
        (to, half * 0.95, half * 0.93, SILL + 0.006, belt * 0.9),
    ];
    body(scene, &hull, paint, 0.006);
    let shield = [
        Spot(to - 0.0032, -half * 0.86, belt + 0.004),
        Spot(to - 0.0032, half * 0.86, belt + 0.004),
        Spot(to - 0.0272, half * 0.82, high - 0.012),
        Spot(to - 0.0272, -half * 0.82, high - 0.012),
    ];
    scene.slab(&shield, 0.003, PANE);
    let doors = (from + 0.014, to - 0.034);
    scene.cuboid(
        doors,
        (-half - 0.001, half + 0.001),
        (belt, high - 0.014),
        PANE,
        0.0,
    );
    lamps(scene, to, half, (belt * 0.45, belt * 0.68), true);
    let grille = (to - 0.004, to + 0.002);
    scene.cuboid(
        grille,
        (-half * 0.4, half * 0.4),
        (SILL + 0.01, belt * 0.7),
        DARK,
        0.002,
    );
    for side in [-1.0, 1.0] {
        let ys = (side * (half + 0.008) - 0.005, side * (half + 0.008) + 0.005);
        scene.cuboid(
            (to - 0.03, to - 0.024),
            ys,
            (belt, belt + 0.03),
            DARK,
            0.002,
        );
    }
}

/// A box with a frame, such as the load of a truck.
fn load(scene: &mut Scene, xs: Span, half: f64, zs: Span, paint: Paint) {
    scene.cuboid(xs, (-half, half), zs, paint, 0.004);
    let edge = shade(paint.color, 0.86);
    for x in [xs.0 + 0.003, xs.1 - 0.003] {
        let post = (x - 0.003, x + 0.003);
        let ys = (-half - 0.0015, half + 0.0015);
        scene.cuboid(post, ys, (zs.0, zs.1 + 0.0015), edge, 0.001);
    }
    let floor = (zs.0 - 0.012, zs.0);
    scene.cuboid(xs, (-half * 0.95, half * 0.95), floor, DARK, 0.0);
}

/// Windows along both sides between pillars.
fn panes(scene: &mut Scene, xs: Span, half: f64, zs: Span, count: usize) {
    let step = (xs.1 - xs.0) / count as f64;
    for at in 0..count {
        let from = xs.0 + at as f64 * step;
        let pane = (from + 0.004, from + step - 0.004);
        scene.cuboid(pane, (-half - 0.0015, half + 0.0015), zs, PANE, 0.0);
    }
}

/// Which way a bus leans on its long body: its roof, stripe, doors and lamps.
fn coach(scene: &mut Scene, xs: Span, half: f64, high: f64, floors: usize) {
    let paint = Satin.on(MAIN);
    scene.cuboid(xs, (-half, half), (SILL - 0.004, high), paint, 0.012);
    let each = (high - 0.05) / floors as f64;
    for floor in 0..floors {
        let z = 0.062 + floor as f64 * each;
        let zs = (z, z + each - 0.03);
        panes(scene, (xs.0 + 0.02, xs.1 - 0.02), half, zs, 9);
    }
    let zs = (0.036, 0.05);
    let ys = (-half - 0.001, half + 0.001);
    scene.cuboid((xs.0 + 0.012, xs.1 - 0.012), ys, zs, Satin.on(SECOND), 0.0);
    // Doors are on the right.
    for x in [xs.1 - 0.06, f64::midpoint(xs.0, xs.1) - 0.02] {
        let door = (-half - 0.0025, -half);
        scene.cuboid((x, x + 0.034), door, (SILL, 0.108), PANE, 0.0);
        let post = (x + 0.016, x + 0.018);
        scene.cuboid(post, (door.0 - 0.001, door.1), (SILL, 0.108), DARK, 0.0);
    }
    for x in [xs.0 + 0.09, xs.1 - 0.14] {
        let ys = (-half * 0.6, half * 0.6);
        scene.cuboid(
            (x, x + 0.07),
            ys,
            (high, high + 0.012),
            shade(MAIN, 0.92),
            0.004,
        );
    }
}

fn bus_front(scene: &mut Scene, x: f64, half: f64, high: f64) {
    let glass = (x - 0.004, x + 0.003);
    scene.cuboid(
        glass,
        (-half * 0.88, half * 0.88),
        (0.066, high - 0.03),
        PANE,
        0.002,
    );
    let sign = (x - 0.004, x + 0.004);
    let zs = (high - 0.027, high - 0.012);
    scene.cuboid(sign, (-half * 0.7, half * 0.7), zs, Glow.on(0xff_b83a), 0.0);
    lamps(scene, x, half, (0.034, 0.047), true);
}

fn bus_rear(scene: &mut Scene, x: f64, half: f64, high: f64) {
    let glass = (x - 0.003, x + 0.004);
    scene.cuboid(
        glass,
        (-half * 0.7, half * 0.7),
        (high * 0.62, high - 0.03),
        PANE,
        0.002,
    );
    lamps(scene, x, half, (0.04, 0.056), false);
}

fn beacons(scene: &mut Scene, x: f64, half: f64, z: f64, colors: [Rgb; 2]) {
    scene.cuboid(
        (x - 0.012, x + 0.012),
        (-half, half),
        (z, z + 0.006),
        DARK,
        0.0,
    );
    for (color, side) in colors.into_iter().zip([-1.0, 1.0]) {
        let ys = if side < 0.0 {
            (-half, -0.006)
        } else {
            (0.006, half)
        };
        scene.cuboid(
            (x - 0.01, x + 0.01),
            ys,
            (z + 0.004, z + 0.018),
            Glow.on(color),
            0.004,
        );
    }
}

fn tank(scene: &mut Scene, xs: Span, radius: f64, z: f64, paint: Paint) {
    let at = |x: f64| Spot(x, 0.0, z);
    scene.rod(at(xs.0 + 0.012), at(xs.1 - 0.012), radius, paint, 20);
    scene.cone(
        at(xs.0),
        at(xs.0 + 0.012),
        (radius * 0.8, radius),
        paint,
        20,
    );
    scene.cone(
        at(xs.1 - 0.012),
        at(xs.1),
        (radius, radius * 0.8),
        paint,
        20,
    );
    for share in [0.2, 0.5, 0.8] {
        let x = xs.0 + (xs.1 - xs.0) * share;
        scene.rod(at(x - 0.003), at(x + 0.003), radius + 0.0015, STEEL, 20);
    }
}

pub fn of_fleet(scene: &mut Scene, name: &str) {
    let (paint, second, third) = (Satin.on(MAIN), Satin.on(SECOND), Satin.on(THIRD));
    const RED: Paint = Satin.on(0xd2_3322);
    const HALF: f64 = 0.1;
    match name {
        "delivery_van" => {
            cab(scene, (0.1, 0.235), HALF, 0.15, paint);
            scene.cuboid((-0.235, 0.12), (-HALF, HALF), (SILL, 0.19), paint, 0.012);
            let stripe = (-HALF - 0.001, HALF + 0.001);
            scene.cuboid((-0.21, 0.1), stripe, (0.075, 0.105), second, 0.0);
            scene.cuboid((-0.13, -0.03), stripe, (0.12, 0.16), third, 0.0);
            lamps(scene, -0.235, HALF, (0.05, 0.075), false);
            wheels(scene, &[-0.145, 0.155], HALF, 0.034);
        }
        "step_van" => {
            scene.cuboid((-0.24, 0.17), (-HALF, HALF), (SILL, 0.205), paint, 0.01);
            cab(scene, (0.15, 0.235), HALF * 0.98, 0.17, paint);
            scene.cuboid(
                (-0.23, 0.16),
                (-HALF * 0.9, HALF * 0.9),
                (0.203, 0.209),
                WHITE,
                0.0,
            );
            let stripe = (-HALF - 0.001, HALF + 0.001);
            scene.cuboid((-0.22, 0.15), stripe, (0.05, 0.068), second, 0.0);
            scene.cuboid((-0.17, 0.0), stripe, (0.1, 0.16), second, 0.0);
            lamps(scene, -0.24, HALF, (0.05, 0.075), false);
            wheels(scene, &[-0.15, 0.165], HALF, 0.034);
        }
        "box_truck" | "cooler_truck" => {
            cab(scene, (0.15, 0.285), HALF, 0.168, paint);
            load(scene, (-0.285, 0.14), HALF * 1.04, (0.06, 0.24), second);
            let side = (-HALF * 1.04 - 0.001, HALF * 1.04 + 0.001);
            if name == "cooler_truck" {
                scene.cuboid((0.138, 0.165), (-0.06, 0.06), (0.17, 0.225), WHITE, 0.006);
                scene.cuboid((-0.26, 0.11), side, (0.085, 0.11), third, 0.0);
            } else {
                scene.cuboid((-0.2, 0.05), side, (0.12, 0.18), third, 0.0);
            }
            lamps(scene, -0.285, HALF, (0.045, 0.058), false);
            wheels(scene, &[-0.19, 0.205], HALF, 0.036);
        }
        "flatbed" => {
            cab(scene, (0.15, 0.285), HALF, 0.168, paint);
            scene.cuboid(
                (-0.285, 0.14),
                (-0.104, 0.104),
                (0.05, 0.066),
                0xa8_7d50u32,
                0.0,
            );
            scene.cuboid((0.13, 0.142), (-0.1, 0.1), (0.066, 0.15), STEEL, 0.0);
            for (at, y) in [-0.06, 0.0, 0.06].into_iter().enumerate() {
                for level in 0..3 - at {
                    let z = 0.086 + level as f64 * 0.036;
                    let (from, to) = (Spot(-0.26, y, z), Spot(0.11, y, z));
                    scene.rod(from, to, 0.018, 0xb8_8a58u32, 10);
                }
            }
            for x in [-0.18, 0.02] {
                scene.cuboid((x, x + 0.008), (-0.082, 0.082), (0.066, 0.172), third, 0.0);
            }
            lamps(scene, -0.285, HALF, (0.05, 0.062), false);
            wheels(scene, &[-0.19, 0.205], HALF, 0.036);
        }
        "container_truck" | "tanker" | "curtain_truck" => {
            cab(scene, (0.24, 0.385), HALF, 0.185, paint);
            let xs = (-0.4, 0.21);
            match name {
                "tanker" => {
                    tank(scene, xs, 0.082, 0.15, Metal.on(0xd5_dadb));
                    let ys = (-0.084, 0.084);
                    scene.cuboid((-0.36, 0.17), ys, (0.14, 0.158), second, 0.0);
                    scene.cuboid((-0.38, 0.2), (-0.05, 0.05), (0.05, 0.075), DARK, 0.0);
                }
                "container_truck" => {
                    load(scene, xs, HALF, (0.07, 0.25), second);
                    for rib in 1..18 {
                        let x = xs.0 + f64::from(rib) * 0.0339;
                        let ys = (-HALF - 0.002, HALF + 0.002);
                        let color = shade(SECOND, 0.88);
                        scene.cuboid((x - 0.002, x + 0.002), ys, (0.078, 0.244), color, 0.0);
                    }
                }
                _ => {
                    load(scene, xs, HALF * 1.03, (0.066, 0.25), second);
                    let ys = (-HALF * 1.03 - 0.001, HALF * 1.03 + 0.001);
                    scene.cuboid((-0.3, 0.1), ys, (0.12, 0.2), third, 0.0);
                    scene.cuboid((-0.39, 0.2), ys, (0.066, 0.08), STEEL, 0.0);
                }
            }
            for side in [-1.0, 1.0] {
                let at = |z| Spot(0.232, side * 0.075, z);
                scene.rod(at(0.06), at(0.225), 0.007, STEEL, 8);
            }
            lamps(scene, -0.4, HALF, (0.045, 0.06), false);
            wheels(scene, &[-0.33, -0.25, 0.17, 0.315], HALF, 0.036);
        }
        "city_bus" | "double_decker" => {
            let high = if name == "city_bus" { 0.185 } else { 0.285 };
            let floors = if name == "city_bus" { 1 } else { 2 };
            coach(scene, (-0.385, 0.385), 0.104, high, floors);
            bus_front(scene, 0.385, 0.104, high);
            bus_rear(scene, -0.385, 0.104, high);
            wheels(scene, &[-0.24, 0.25], 0.102, 0.036);
        }
        "long_bus" | "express_bus" => {
            coach(scene, (0.02, 0.44), 0.104, 0.19, 1);
            coach(scene, (-0.44, -0.04), 0.104, 0.19, 1);
            for fold in 0..5 {
                let x = -0.046 + f64::from(fold) * 0.016;
                let by = if fold % 2 == 0 { 0.1 } else { 0.094 };
                scene.cuboid((x, x + 0.014), (-by, by), (0.03, 0.182), 0x3a_3f44u32, 0.0);
            }
            bus_front(scene, 0.44, 0.104, 0.19);
            bus_rear(scene, -0.44, 0.104, 0.19);
            wheels(scene, &[-0.33, -0.12, 0.31], 0.102, 0.036);
            if name == "express_bus" {
                let fin = (0.19, 0.206);
                scene.cuboid((-0.4, 0.41), (-0.07, 0.07), fin, second, 0.006);
            }
        }
        "tram" | "old_tram" => {
            let (half, high) = (0.098, 0.2);
            let cars: &[Span] = if name == "tram" {
                &[(-0.45, -0.16), (-0.14, 0.14), (0.16, 0.45)]
            } else {
                &[(-0.32, 0.32)]
            };
            for &(from, to) in cars {
                scene.cuboid((from, to), (-half, half), (0.018, high), paint, 0.014);
                let count = ((to - from) / 0.055).round() as usize;
                panes(
                    scene,
                    (from + 0.018, to - 0.018),
                    half,
                    (0.09, 0.162),
                    count,
                );
                let ys = (-half - 0.001, half + 0.001);
                scene.cuboid((from + 0.012, to - 0.012), ys, (0.04, 0.06), second, 0.0);
                let ys = (-half * 0.6, half * 0.6);
                scene.cuboid(
                    (from + 0.05, to - 0.05),
                    ys,
                    (high, high + 0.014),
                    0xc9_cccbu32,
                    0.004,
                );
            }
            for x in [-0.15, 0.15] {
                if name == "tram" {
                    let xs = (x - 0.012, x + 0.012);
                    scene.cuboid(xs, (-0.088, 0.088), (0.03, 0.19), 0x3a_3f44u32, 0.0);
                }
            }
            let end = cars[cars.len() - 1].1;
            bus_front(scene, end, half, high);
            bus_rear(scene, -end, half, high);
            if name == "old_tram" {
                scene.cuboid((-0.3, 0.3), (-0.075, 0.075), (0.2, 0.218), third, 0.006);
            }
            // The arm that reaches for the wire.
            let points = [(-0.05, 0.215), (0.03, 0.25), (-0.03, 0.285)];
            for pair in points.windows(2) {
                let [from, to] = [pair[0], pair[1]].map(|(x, z)| Spot(x, 0.0, z));
                scene.rod(from, to, 0.004, DARK, 6);
            }
            scene.cuboid((-0.035, -0.025), (-0.06, 0.06), (0.283, 0.289), DARK, 0.0);
            wheels(scene, &[-end * 0.72, end * 0.72], half - 0.01, 0.026);
        }
        "fire_engine" | "ladder_truck" => {
            cab(scene, (0.13, 0.31), HALF, 0.17, RED);
            scene.cuboid((-0.31, 0.125), (-HALF, HALF), (0.035, 0.165), RED, 0.006);
            let ys = (-HALF - 0.001, HALF + 0.001);
            scene.cuboid((-0.31, 0.3), ys, (0.06, 0.074), Glow.on(0xf6_e9a8), 0.0);
            for at in 0..4 {
                let x = -0.29 + f64::from(at) * 0.1;
                let door = (x, x + 0.085);
                scene.cuboid(door, ys, (0.085, 0.15), Metal.on(0xc9_cdce), 0.0);
            }
            let (z, tilt) = if name == "ladder_truck" {
                (0.19, 0.06)
            } else {
                (0.176, 0.0)
            };
            for y in [-0.028, 0.028] {
                let from = Spot(-0.32, y, z + tilt);
                scene.rod(from, Spot(0.27, y, z), 0.005, 0xe8_e9e6u32, 6);
            }
            for rung in 0..14 {
                let share = f64::from(rung) / 13.0;
                let at = |y| Spot(-0.31 + share * 0.57, y, z + tilt * (1.0 - share));
                scene.rod(at(-0.028), at(0.028), 0.003, 0xe8_e9e6u32, 5);
            }
            if name == "ladder_truck" {
                scene.cuboid((-0.36, -0.31), (-0.035, 0.035), (0.225, 0.27), WHITE, 0.004);
                scene.rod(
                    Spot(0.0, 0.0, 0.165),
                    Spot(0.0, 0.0, 0.21),
                    0.035,
                    STEEL,
                    14,
                );
            }
            beacons(scene, 0.22, 0.075, 0.17, [0xff_4a36, 0x4a_8cff]);
            lamps(scene, -0.31, HALF, (0.045, 0.06), false);
            wheels(scene, &[-0.19, 0.215], HALF, 0.037);
        }
        "patrol_car" | "patrol_suv" => {
            let (like, roof) = if name == "patrol_car" {
                ("sedan", 0.134)
            } else {
                ("suv", 0.162)
            };
            let first = scene.parts.len();
            car(scene, like);
            // White, with doors and a hood in dark blue.
            for part in &mut scene.parts[first..] {
                if let crate::scene::Skin::Plain(paint) = &mut part.skin
                    && paint.color == MAIN
                {
                    paint.color = 0xf2_f3f1;
                }
            }
            let half = if name == "patrol_car" { 0.0905 } else { 0.0965 };
            let blue = Satin.on(0x24_4f9e);
            scene.cuboid((-0.13, 0.08), (-half, half), (0.045, 0.066), blue, 0.0);
            beacons(scene, -0.03, 0.06, roof + 0.008, [0xff_4a36, 0x4a_8cff]);
        }
        "ambulance" => {
            const BODY: Paint = Satin.on(0xf4_f4ef);
            cab(scene, (0.1, 0.24), HALF, 0.155, BODY);
            scene.cuboid((-0.24, 0.12), (-HALF, HALF), (SILL, 0.2), BODY, 0.008);
            let ys = (-HALF - 0.001, HALF + 0.001);
            scene.cuboid((-0.24, 0.2), ys, (0.07, 0.09), RED, 0.0);
            for (xs, zs) in [
                ((-0.11, -0.02), (0.13, 0.152)),
                ((-0.076, -0.054), (0.108, 0.174)),
            ] {
                scene.cuboid(xs, ys, zs, RED, 0.0);
            }
            for (xs, ys) in [
                ((-0.13, 0.0), (-0.014, 0.014)),
                ((-0.079, -0.051), (-0.065, 0.065)),
            ] {
                scene.cuboid(xs, ys, (0.199, 0.2015), RED, 0.0);
            }
            beacons(scene, 0.09, 0.07, 0.2, [0xff_4a36, 0x4a_8cff]);
            lamps(scene, -0.24, HALF, (0.05, 0.075), false);
            wheels(scene, &[-0.145, 0.16], HALF, 0.034);
        }
        "garbage_truck" | "recycling_truck" => {
            cab(scene, (0.16, 0.29), HALF, 0.175, paint);
            let is_round = name == "garbage_truck";
            let hull = [
                (-0.29, HALF * 0.95, HALF * 0.8, 0.05, 0.13),
                (-0.23, HALF * 1.03, HALF * 0.85, 0.045, 0.235),
                (0.12, HALF * 1.03, HALF * 0.85, 0.045, 0.235),
                (0.15, HALF * 1.0, HALF * 0.8, 0.045, 0.2),
            ];
            if is_round {
                body(scene, &hull, second, 0.012);
            } else {
                load(scene, (-0.27, 0.145), HALF * 1.03, (0.05, 0.23), second);
                let sign = (-HALF * 1.03 - 0.001, HALF * 1.03 + 0.001);
                scene.cuboid((-0.15, 0.03), sign, (0.1, 0.18), WHITE, 0.0);
            }
            for x in [-0.12, 0.0] {
                let ys = (-HALF * 1.04, HALF * 1.04);
                scene.cuboid((x, x + 0.01), ys, (0.045, 0.12), shade(SECOND, 0.8), 0.0);
            }
            scene.cuboid((-0.31, -0.28), (-0.07, 0.07), (0.05, 0.11), DARK, 0.004);
            beacons(scene, 0.2, 0.05, 0.175, [0xff_b23c, 0xff_b23c]);
            lamps(scene, -0.29, HALF, (0.05, 0.065), false);
            wheels(scene, &[-0.19, -0.11, 0.215], HALF, 0.036);
        }
        _ => unreachable!("there is no vehicle {name}"),
    }
}
