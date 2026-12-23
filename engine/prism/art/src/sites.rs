//! Places where something is being built, in four stages for each density. Their crane is drawn
//! by the map as far as it moves, so its arm lies where `crane_pose` of the map puts it.

use crate::blocks::{Block, CONTAINER, Look, container, mirrored, plain_window};
use crate::chance::Chance;
use crate::color::Finish::{Brick, Glass, Matte, Satin};
use crate::color::Rgb;
use crate::scene::{Gable, Scene, Span, Spot, WHITE, Wall, gable_roof};
use crate::shops::BRICKS;

const YELLOW: Rgb = 0xf0_b12c;
const DARK: Rgb = 0x26_2a2d;
const SLAB: Rgb = 0xc2_beb3;
const WOOD: Rgb = 0xd0_a56c;

/// How large a site is and how high it gets.
struct Plan {
    xs: Span,
    ys: Span,
    floors: usize,
    floor: f64,
    /// Where the arm of the crane is.
    crane: Option<f64>,
}

fn plan(density: &str) -> Plan {
    let (half, floors, floor, crane) = match density {
        "low" => (0.24, 2, 0.15, None),
        "medium" => (0.32, 4, 0.148, Some(1.214)),
        _ => (0.26, 9, 0.142, Some(1.7)),
    };
    let ys = if density == "low" {
        (-0.16, 0.24)
    } else {
        (-0.24, 0.24)
    };
    Plan {
        xs: (-half, if crane.is_some() { 0.2 } else { half }),
        ys,
        floors,
        floor,
        crane,
    }
}

fn excavator(scene: &mut Scene, (x, y): (f64, f64), turn: f64) {
    let first = scene.parts.len();
    let paint = Satin.on(YELLOW);
    for y in [-0.03, 0.03] {
        scene.cuboid(
            (-0.05, 0.05),
            (y - 0.011, y + 0.011),
            (0.0, 0.026),
            DARK,
            0.006,
        );
    }
    scene.cuboid((-0.052, 0.03), (-0.032, 0.032), (0.03, 0.062), paint, 0.005);
    scene.cuboid(
        (-0.005, 0.032),
        (0.004, 0.032),
        (0.062, 0.1),
        Glass.on(0x2f_4452),
        0.003,
    );
    let arm = [(0.02, 0.055), (0.085, 0.125), (0.15, 0.085), (0.145, 0.03)];
    for pair in arm.windows(2) {
        let [from, to] = [pair[0], pair[1]].map(|(x, z)| Spot(x, -0.012, z));
        scene.rod(from, to, 0.008, paint, 6);
    }
    scene.cuboid(
        (0.122, 0.156),
        (-0.034, 0.01),
        (0.008, 0.038),
        0x50_565au32,
        0.004,
    );
    scene.place(first, Spot(x, y, 0.004), turn, 1.5);
}

fn heap(scene: &mut Scene, (x, y): (f64, f64), radius: f64, color: Rgb) {
    let at = |z| Spot(x, y, z);
    scene.cone(
        at(0.0),
        at(radius * 0.62),
        (radius, radius * 0.18),
        color,
        11,
    );
}

/// Boards around the site, with a gate to the street.
fn hoarding(scene: &mut Scene, color: Rgb) {
    const EDGE: f64 = 0.455;
    const HIGH: f64 = 0.06;
    for (xs, ys) in [
        ((-EDGE, -0.1), (-EDGE, -EDGE + 0.008)),
        ((0.12, EDGE), (-EDGE, -EDGE + 0.008)),
        ((-EDGE, EDGE), (EDGE - 0.008, EDGE)),
        ((-EDGE, -EDGE + 0.008), (-EDGE, EDGE)),
        ((EDGE - 0.008, EDGE), (-EDGE, EDGE)),
    ] {
        scene.cuboid(xs, ys, (0.0, HIGH), Satin.on(color), 0.0);
        let cap = ((xs.0 - 0.002, xs.1 + 0.002), (ys.0 - 0.002, ys.1 + 0.002));
        scene.cuboid(cap.0, cap.1, (HIGH, HIGH + 0.007), WHITE, 0.0);
    }
}

/// Everything of a crane that stands still.
fn crane(scene: &mut Scene, arm: f64) {
    const X: f64 = 0.3;
    const Y: f64 = 0.36;
    let paint = Satin.on(YELLOW);
    scene.cuboid(
        (X - 0.06, X + 0.06),
        (Y - 0.06, Y + 0.06),
        (0.0, 0.03),
        SLAB,
        0.003,
    );
    let sides = [(-0.02, -0.02), (0.02, -0.02), (0.02, 0.02), (-0.02, 0.02)];
    for (at, (dx, dy)) in sides.into_iter().enumerate() {
        let (nx, ny) = sides[(at + 1) % 4];
        let corner = |z| Spot(X + dx, Y + dy, z);
        scene.rod(corner(0.03), corner(arm), 0.0045, paint, 6);
        let steps = (arm / 0.05) as usize;
        for step in 0..steps {
            let (low, high) = (0.03 + step as f64 * 0.05, 0.08 + step as f64 * 0.05);
            let high = high.min(arm);
            let (a, b) = if step % 2 == 0 {
                ((dx, dy), (nx, ny))
            } else {
                ((nx, ny), (dx, dy))
            };
            scene.rod(
                Spot(X + a.0, Y + a.1, low),
                Spot(X + b.0, Y + b.1, high),
                0.0025,
                paint,
                4,
            );
        }
    }
    let top = arm + 0.13;
    scene.cone(Spot(X, Y, arm), Spot(X, Y, top), (0.024, 0.005), paint, 4);
    scene.cuboid(
        (X - 0.05, X - 0.018),
        (Y - 0.05, Y - 0.012),
        (arm - 0.045, arm),
        Glass.on(0x5a_7f90),
        0.002,
    );
    // The arm to the south carries the load, and the one to the north a weight.
    let (south, north) = (-0.38, 0.56);
    for (dx, up) in [(-0.012, 0.0), (0.012, 0.0), (0.0, 0.03)] {
        scene.rod(
            Spot(X + dx, south, arm + up),
            Spot(X + dx, north, arm + up),
            0.0035,
            paint,
            6,
        );
    }
    for step in 0..23 {
        let y = south + f64::from(step) * 0.04;
        let next = f64::min(y + 0.04, north);
        for dx in [-0.012, 0.012] {
            scene.rod(
                Spot(X + dx, y, arm),
                Spot(X, y + 0.02, arm + 0.03),
                0.002,
                paint,
                4,
            );
            scene.rod(
                Spot(X, y + 0.02, arm + 0.03),
                Spot(X + dx, next, arm),
                0.002,
                paint,
                4,
            );
        }
    }
    scene.cuboid(
        (X - 0.022, X + 0.022),
        (north - 0.07, north),
        (arm - 0.05, arm + 0.01),
        0x8c_9295u32,
        0.002,
    );
    for y in [south + 0.1, north - 0.04] {
        scene.rod(Spot(X, Y, top), Spot(X, y, arm + 0.03), 0.0018, DARK, 4);
    }
}

/// Bars that stick out where the next floor will be.
fn bars(scene: &mut Scene, (x, y): (f64, f64), z: f64) {
    for (dx, dy) in [
        (-0.008, -0.008),
        (0.008, -0.008),
        (0.008, 0.008),
        (-0.008, 0.008),
    ] {
        let at = |z| Spot(x + dx, y + dy, z);
        scene.rod(at(z), at(z + 0.04), 0.0018, 0xa8_5a3cu32, 4);
    }
}

fn columns(plan: &Plan) -> Vec<(f64, f64)> {
    let mut all = Vec::new();
    let across = ((plan.xs.1 - plan.xs.0) / 0.17).round() as usize;
    let deep = ((plan.ys.1 - plan.ys.0) / 0.17).round() as usize;
    for row in 0..=deep {
        for column in 0..=across {
            let x =
                plan.xs.0 + 0.015 + (plan.xs.1 - plan.xs.0 - 0.03) * column as f64 / across as f64;
            let y = plan.ys.0 + 0.015 + (plan.ys.1 - plan.ys.0 - 0.03) * row as f64 / deep as f64;
            all.push((x, y));
        }
    }
    all
}

fn frame(scene: &mut Scene, plan: &Plan, floors: usize) {
    for floor in 0..floors {
        let z = 0.02 + floor as f64 * plan.floor;
        for (x, y) in columns(plan) {
            let post = ((x - 0.011, x + 0.011), (y - 0.011, y + 0.011));
            scene.cuboid(post.0, post.1, (z, z + plan.floor - 0.014), SLAB, 0.0);
        }
        let zs = (z + plan.floor - 0.014, z + plan.floor);
        scene.cuboid(plan.xs, plan.ys, zs, 0xce_cabfu32, 0.0);
    }
    let top = 0.02 + floors as f64 * plan.floor;
    for at in columns(plan) {
        bars(scene, at, top);
    }
    for at in 0..3 {
        let x = plan.xs.0 + 0.06 + f64::from(at) * 0.07;
        scene.cuboid(
            (x, x + 0.045),
            (plan.ys.0 + 0.05, plan.ys.0 + 0.12),
            (top, top + 0.02),
            WOOD,
            0.0,
        );
    }
}

/// Poles and boards in front of the wall.
fn scaffold(scene: &mut Scene, wall: Wall, (from, to): Span, top: f64, net: Rgb) {
    let count = ((to - from) / 0.1).round().max(1.0) as usize;
    let levels = (top / 0.1).floor() as usize;
    for at in 0..=count {
        let u = from + (to - from) * at as f64 / count as f64;
        for out in [0.012, 0.045] {
            wall.cuboid(
                scene,
                (u - 0.0022, u + 0.0022),
                (0.0, top + 0.03),
                (out, out + 0.0044),
                0x9f_a7aau32,
            );
        }
    }
    for level in 1..=levels {
        let z = level as f64 * 0.1;
        wall.cuboid(scene, (from, to), (z - 0.005, z), (0.01, 0.05), WOOD);
        wall.cuboid(
            scene,
            (from, to),
            (z + 0.03, z + 0.034),
            (0.045, 0.049),
            0x9f_a7aau32,
        );
        if level % 3 == 1 {
            let (a, b) = Block::bay((from, to), 2, level % 2);
            wall.cuboid(scene, (a, b), (z, z + 0.092), (0.05, 0.052), net);
        }
    }
}

fn yard(scene: &mut Scene, look: &mut Look, stage: &str) {
    scene.lawn(1100 + look.form, 0.4);
    scene.flat((-0.46, 0.46), (-0.46, 0.46), (0.0, 0.004), 0xb0_9068u32);
    for _ in 0..14 {
        let (x, y) = (
            look.chance.between(-0.42, 0.36),
            look.chance.between(-0.42, 0.36),
        );
        let (width, deep) = (
            look.chance.between(0.02, 0.07),
            look.chance.between(0.015, 0.05),
        );
        let color = look.chance.pick(&[0xa0_825c, 0xbd_9d74, 0xa8_8862]);
        scene.flat((x, x + width), (y, y + deep), (0.0, 0.0048), color);
    }
    scene.flat((-0.1, 0.12), (-0.6, -0.3), (0.0, 0.006), 0x9c_9384u32);
    let color = look.color(&[0x3a_78b0, 0xe0_8a2c, 0x3f_8a5c, 0xc8_412f, 0x5b_6a7a]);
    hoarding(scene, color);
    if stage != "site" {
        container(scene, (-0.34, -0.36), 0.0, WHITE);
        container(scene, (-0.34, -0.36), CONTAINER, color);
        plain_window(
            scene,
            Wall::Front(-0.405),
            -0.36,
            CONTAINER + 0.032,
            (0.036, 0.03),
            WHITE,
        );
        plain_window(
            scene,
            Wall::Front(-0.405),
            -0.31,
            CONTAINER + 0.032,
            (0.036, 0.03),
            WHITE,
        );
    }
    for at in 0..3 {
        let x = 0.26 + f64::from(at) * 0.05;
        for level in 0..2 {
            let z = 0.004 + f64::from(level) * 0.018;
            scene.cuboid((x, x + 0.04), (-0.42, -0.32), (z, z + 0.014), WOOD, 0.0);
        }
    }
}

pub fn site(scene: &mut Scene, density: &str, stage: &str, style: usize) {
    let mut look = Look::new(&format!("site|{density}|{stage}"), style);
    let plan = plan(density);
    yard(scene, &mut look, stage);
    let (xs, ys) = (plan.xs, plan.ys);
    let brick = Brick.on(BRICKS[style * 3 % 10]);
    let net = look.color(&[0x4d_9a6a, 0x3a_78b0, 0xe0_8a2c, 0x4d_9a6a, 0x3a_78b0]);
    match stage {
        "site" => {
            // Strings between posts show where the walls will be.
            for (x, y) in [(xs.0, ys.0), (xs.1, ys.0), (xs.1, ys.1), (xs.0, ys.1)] {
                scene.rod(Spot(x, y, 0.0), Spot(x, y, 0.05), 0.004, 0xe0_632eu32, 6);
            }
            for y in [ys.0, ys.1] {
                scene.rod(Spot(xs.0, y, 0.04), Spot(xs.1, y, 0.04), 0.0014, WHITE, 4);
            }
            for x in [xs.0, xs.1] {
                scene.rod(Spot(x, ys.0, 0.04), Spot(x, ys.1, 0.04), 0.0014, WHITE, 4);
            }
            let pit = ((xs.0 + 0.04, xs.1 - 0.12), (ys.0 + 0.06, ys.1 - 0.04));
            scene.flat(pit.0, pit.1, (0.003, 0.0055), 0x86_6a48u32);
            let flip = look.flip();
            excavator(
                scene,
                (0.02 * flip, 0.02),
                if flip > 0.0 { 0.6 } else { 2.5 },
            );
            heap(scene, (0.3 * flip, 0.24), 0.1, 0x9c_7d54);
            heap(scene, (0.22 * flip, 0.32), 0.075, 0xa8_8862);
            if density != "low" {
                excavator(
                    scene,
                    (-0.24 * flip, 0.28),
                    if flip > 0.0 { -0.4 } else { 3.5 },
                );
                heap(scene, (0.34 * flip, 0.06), 0.07, 0x9c_7d54);
            }
        }
        "foundation" => {
            scene.cuboid(
                (xs.0 - 0.02, xs.1 + 0.02),
                (ys.0 - 0.02, ys.1 + 0.02),
                (0.0, 0.02),
                SLAB,
                0.002,
            );
            for at in columns(&plan) {
                bars(scene, at, 0.02);
            }
            // Boards hold the concrete of the first walls.
            let part = Block {
                xs,
                ys,
                z: 0.02,
                floors: 1,
                floor: 0.05,
            };
            for (wall, along) in &part.walls()[..3] {
                wall.cuboid(scene, *along, (0.02, 0.07), (-0.012, 0.0), SLAB);
                wall.cuboid(scene, *along, (0.02, 0.062), (0.0, 0.006), WOOD);
            }
            let flip = look.flip();
            heap(scene, (0.38, -0.2), 0.055, 0xc9_bfa8);
            excavator(
                scene,
                (-0.34 * flip, 0.36),
                if flip > 0.0 { 0.0 } else { 3.1 },
            );
            if density == "high" {
                let core = ((-0.12, 0.04), (-0.08, 0.1));
                scene.cuboid(core.0, core.1, (0.02, 0.19), SLAB, 0.0);
            }
        }
        _ => {
            scene.cuboid(
                (xs.0 - 0.02, xs.1 + 0.02),
                (ys.0 - 0.02, ys.1 + 0.02),
                (0.0, 0.02),
                SLAB,
                0.002,
            );
            let is_facade = stage == "facade";
            if density == "low" {
                house(scene, &plan, style, is_facade, &mut look.chance);
            } else {
                let floors = if is_facade {
                    plan.floors
                } else {
                    plan.floors * 2 / 3
                };
                frame(scene, &plan, floors);
                let top = 0.02 + floors as f64 * plan.floor;
                let core = ((-0.12, 0.04), (-0.06, 0.12));
                scene.cuboid(core.0, core.1, (0.02, top + 0.07), SLAB, 0.0);
                let block = Block {
                    xs,
                    ys,
                    z: 0.02,
                    floors,
                    floor: plan.floor,
                };
                if is_facade {
                    // Walls come from below, and are not at the top yet.
                    let done = Block {
                        floors: floors * 3 / 5,
                        ..block
                    };
                    let wall = if density == "medium" {
                        brick
                    } else {
                        Glass.on(0x5d_94b3)
                    };
                    for (side, along) in done.walls() {
                        side.cuboid(scene, along, (0.02, done.top()), (-0.004, 0.004), wall);
                        let count = ((along.1 - along.0) / 0.085).round() as usize;
                        for floor in 0..done.floors {
                            for bay in 0..count {
                                let (a, b) = Block::bay(along, count, bay);
                                let z = 0.02 + floor as f64 * plan.floor;
                                if density == "medium" {
                                    let u = f64::midpoint(a, b);
                                    let first = side;
                                    first.cuboid(
                                        scene,
                                        (u - 0.026, u + 0.026),
                                        (z + 0.03, z + 0.1),
                                        (0.004, 0.008),
                                        crate::scene::WINDOW,
                                    );
                                } else {
                                    side.cuboid(
                                        scene,
                                        (a - 0.003, a + 0.003),
                                        (z, z + plan.floor),
                                        (0.004, 0.01),
                                        WHITE,
                                    );
                                }
                            }
                            let z = 0.02 + (floor + 1) as f64 * plan.floor;
                            side.cuboid(scene, along, (z - 0.006, z + 0.004), (0.004, 0.01), WHITE);
                        }
                    }
                }
                let walls = block.walls();
                scaffold(
                    scene,
                    walls[0].0,
                    walls[0].1,
                    if is_facade { top } else { top * 0.7 },
                    net,
                );
                if is_facade {
                    scaffold(scene, walls[1].0, walls[1].1, top * 0.8, net);
                }
            }
        }
    }
    if let (Some(arm), "structure" | "facade") = (plan.crane, stage) {
        crane(scene, arm);
    }
}

/// A house of wood that gets its walls.
fn house(scene: &mut Scene, plan: &Plan, style: usize, is_facade: bool, chance: &mut Chance) {
    let Plan {
        xs,
        ys,
        floors,
        floor,
        ..
    } = *plan;
    let block = Block {
        xs,
        ys,
        z: 0.02,
        floors,
        floor,
    };
    let top = block.top();
    for (wall, (from, to)) in block.walls() {
        let count = ((to - from) / 0.04).round() as usize;
        for at in 0..=count {
            let u = from + (to - from) * at as f64 / count as f64;
            wall.cuboid(
                scene,
                (u - 0.004, u + 0.004),
                (0.02, top),
                (-0.012, 0.0),
                WOOD,
            );
        }
        for level in 0..=floors {
            let z = 0.02 + level as f64 * floor;
            wall.cuboid(
                scene,
                (from, to),
                (z - 0.004, z + 0.008),
                (-0.012, 0.001),
                WOOD,
            );
        }
        if is_facade {
            let high = if matches!(wall, Wall::Front(_) | Wall::Right(_)) {
                floor + 0.02
            } else {
                top
            };
            wall.cuboid(
                scene,
                (from, to),
                (0.02, high),
                (-0.002, 0.004),
                Matte.on(0xd9_c8a0),
            );
            let count = ((to - from) / 0.13).round() as usize;
            for bay in 0..count {
                let (a, b) = Block::bay((from, to), count, bay);
                plain_window(scene, wall, f64::midpoint(a, b), 0.05, (0.05, 0.062), WHITE);
            }
        }
    }
    scene.cuboid(
        xs,
        ys,
        (0.02 + floor - 0.006, 0.02 + floor),
        0xc9_a87au32,
        0.0,
    );
    let middle = f64::midpoint(ys.0, ys.1);
    let ridge = top + 0.13;
    let count = 11;
    for at in 0..=count {
        let x = xs.0 + (xs.1 - xs.0) * f64::from(at) / f64::from(count);
        for y in [ys.0 - 0.02, ys.1 + 0.02] {
            scene.rod(
                Spot(x, y, top - 0.008),
                Spot(x, middle, ridge),
                0.0045,
                WOOD,
                4,
            );
        }
    }
    scene.rod(
        Spot(xs.0, middle, ridge),
        Spot(xs.1, middle, ridge),
        0.0055,
        WOOD,
        4,
    );
    if is_facade {
        let gable = Gable {
            color: [0x7a_4f43, 0x4f_5b6b, 0x8c_5a3e, 0x5b_6357, 0x6a_4450][style % 5],
            wall: Matte.on(0xd9_c8a0),
            is_deep: false,
            over: 0.02,
        };
        gable_roof(
            scene,
            (xs.0, xs.0 + (xs.1 - xs.0) * 0.6),
            ys,
            (top, 0.14),
            gable,
            chance,
        );
        scaffold(
            scene,
            Wall::Front(ys.0),
            mirrored((xs.0, xs.1), 1.0),
            top,
            0x4d_9a6a,
        );
    }
}
