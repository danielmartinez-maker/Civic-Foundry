//! More buildings, put together from kits. Each design is another mix of masses, walls, roofs
//! and grounds. Their walls, roofs and accents are dyed on the map. All face south.

use std::f64::consts::PI;

use crate::blocks::{
    Block, CONTAINERS, Face, Look, Parapet, balcony, container, mirrored, parapet_roof,
    parking_lines, pipe, plain_window, planter, roll_door, roof_machines, sign, stack, tank,
    trailer, trees,
};
use crate::cars::{Car, PAINTS};
use crate::chance::Chance;
use crate::color::Finish::{Brick, Glass, Glow, Matte, Metal, Satin, Siding, Water};
use crate::color::{Paint, Rgb, shade};
use crate::plants::{hedge, slim_tree};
use crate::scene::{
    Gable, MAIN, SECOND, Scene, Span, Spot, THIRD, WHITE, WINDOW, Wall, gable_roof, hip_roof,
    middle, span,
};
use crate::shops::{awning, shopfront};
use crate::yard::{
    CONCRETE, DOORS, PAVER, TREES, chimney, cooler, fence, garden_bed, garden_table, pool,
};

const DECK: Rgb = 0xc4_beb1;
const ASPHALT: Rgb = 0x5a_5e63;
const SOLAR: Paint = Glass.on(0x27_4a78);

fn look(name: &str, design: usize) -> Look {
    Look {
        form: design % 2,
        style: design,
        chance: Chance::of(name, design),
    }
}

/// Turns what was built from the front to another side.
fn parapet(wall: Paint, height: f64) -> Parapet {
    Parapet {
        wall,
        cap: 0xe9_e4d8,
        height,
        deck: DECK,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Top {
    Gable,
    /// With its ridge from the front to the back.
    Deep,
    Hip,
    Flat,
    /// One slope that rises to the back.
    Shed,
}

/// A part of a house.
struct Part {
    xs: Span,
    ys: Span,
    top: f64,
    roof: Top,
}

fn covered(scene: &mut Scene, part: &Part, wall: Paint, chance: &mut Chance) {
    let Part { xs, ys, top, roof } = *part;
    scene.cuboid(xs, ys, (0.0, top), wall, 0.002);
    let foot = ((xs.0 - 0.006, xs.1 + 0.006), (ys.0 - 0.006, ys.1 + 0.006));
    scene.cuboid(foot.0, foot.1, (0.0, 0.02), 0xb1_a89au32, 0.003);
    let gable = |is_deep| Gable {
        color: SECOND,
        wall,
        is_deep,
        over: 0.032,
    };
    let across = (xs.1 - xs.0).min(ys.1 - ys.0);
    match roof {
        Top::Gable => {
            let rise = (ys.1 - ys.0) * 0.46;
            gable_roof(scene, xs, ys, (top, rise), gable(false), chance);
        }
        Top::Deep => {
            let rise = (xs.1 - xs.0) * 0.5;
            gable_roof(scene, xs, ys, (top, rise), gable(true), chance);
        }
        Top::Hip => hip_roof(
            scene,
            xs,
            ys,
            (top + 0.012, across * 0.42),
            (SECOND, 0.034),
            chance,
        ),
        Top::Flat => {
            let over = ((xs.0 - 0.02, xs.1 + 0.02), (ys.0 - 0.02, ys.1 + 0.02));
            scene.cuboid(over.0, over.1, (top, top + 0.02), SECOND, 0.003);
            let inside = ((xs.0, xs.1), (ys.0, ys.1));
            scene.cuboid(
                inside.0,
                inside.1,
                (top + 0.016, top + 0.022),
                0xb9_b4a9u32,
                0.0,
            );
        }
        Top::Shed => {
            let rise = (ys.1 - ys.0) * 0.3;
            let (a, b, c, d) = (xs.0, xs.1, ys.0, ys.1);
            let corners = vec![
                Spot(a, c, top),
                Spot(b, c, top),
                Spot(b, d, top),
                Spot(a, d, top),
                Spot(a, d, top + rise),
                Spot(b, d, top + rise),
            ];
            let faces = vec![
                vec![1, 2, 5],
                vec![0, 4, 3],
                vec![2, 3, 4, 5],
                vec![0, 1, 5, 4],
            ];
            scene.add(corners, faces, crate::scene::Skin::Plain(wall));
            let slope = rise / (d - c);
            let low = top - 0.035 * slope;
            let high = top + rise + 0.03 * slope;
            let cover = [
                Spot(a - 0.03, c - 0.035, low),
                Spot(b + 0.03, c - 0.035, low),
                Spot(b + 0.03, d + 0.03, high),
                Spot(a - 0.03, d + 0.03, high),
            ];
            scene.slab(&cover, 0.014, SECOND);
        }
    }
}

/// Windows on all floors of a wall, without those near a door.
fn windows(
    scene: &mut Scene,
    wall: Wall,
    (from, to): Span,
    floors: &[f64],
    door: Option<f64>,
    shutters: bool,
) {
    let count = ((to - from) / 0.125).round().max(1.0) as usize;
    let step = (to - from) / count as f64;
    for (floor, &z) in floors.iter().enumerate() {
        for at in 0..count {
            let u = from + (at as f64 + 0.5) * step;
            if floor == 0 && door.is_some_and(|door| (door - u).abs() < 0.085) {
                continue;
            }
            let size = (f64::min(0.07, step * 0.56), 0.08);
            let shutters = (shutters && step > 0.115).then_some(THIRD);
            wall.window(scene, u, z, size, WHITE, shutters);
        }
    }
}

/// All sides of a part of a house.
fn glaze(scene: &mut Scene, part: &Part, door: Option<f64>, shutters: bool) {
    let floors: &[f64] = if part.top > 0.25 {
        &[0.065, 0.215]
    } else {
        &[0.065]
    };
    let (xs, ys) = (part.xs, part.ys);
    windows(scene, Wall::Front(ys.0), xs, floors, door, shutters);
    windows(scene, Wall::Back(ys.1), (-xs.1, -xs.0), floors, None, false);
    windows(scene, Wall::Right(xs.1), ys, floors, None, false);
    windows(scene, Wall::Left(xs.0), (-ys.1, -ys.0), floors, None, false);
}

fn garage(scene: &mut Scene, x: f64, y: f64) {
    let gate = Wall::Front(y);
    gate.cuboid(
        scene,
        (x - 0.083, x + 0.083),
        (0.004, 0.128),
        (-0.002, 0.005),
        WHITE,
    );
    for row in 0..4 {
        let z = f64::from(row) * 0.029;
        let panel = (x - 0.075, x + 0.075);
        gate.cuboid(
            scene,
            panel,
            (0.008 + z, 0.034 + z),
            (0.0, 0.008),
            0xe9_e4d8u32,
        );
    }
}

/// The door with one of five kinds of cover.
fn entrance(scene: &mut Scene, x: f64, y: f64, kind: usize, width: Span) {
    let wall = Wall::Front(y);
    wall.door(scene, x, 0.02, (0.066, 0.135), THIRD, WHITE);
    let around = |by: f64| (x - by, x + by);
    match kind {
        // Along all of the wall.
        0 => {
            let (a, b) = width;
            scene.cuboid((a, b), (y - 0.1, y), (0.0, 0.02), 0xc9_a97fu32, 0.003);
            let count = ((b - a) / 0.12).round().max(2.0) as usize;
            for post in 0..=count {
                let x = a + 0.012 + (b - a - 0.024) * post as f64 / count as f64;
                let xs = (x - 0.007, x + 0.007);
                scene.cuboid(xs, (y - 0.094, y - 0.08), (0.02, 0.158), WHITE, 0.002);
            }
            let cover = [
                Spot(a - 0.02, y - 0.118, 0.156),
                Spot(b + 0.02, y - 0.118, 0.156),
                Spot(b + 0.02, y, 0.19),
                Spot(a - 0.02, y, 0.19),
            ];
            scene.slab(&cover, 0.008, SECOND);
        }
        // Small and with its own gable.
        1 => {
            for side in [-0.045, 0.045] {
                let at = |z| Spot(x + side, y - 0.064, z);
                scene.rod(at(0.0), at(0.16), 0.0065, WHITE, 10);
            }
            let gable = Gable {
                color: SECOND,
                wall: WHITE.into(),
                is_deep: true,
                over: 0.012,
            };
            let mut chance = Chance::of("porch", 0);
            gable_roof(
                scene,
                around(0.052),
                (y - 0.07, y),
                (0.16, 0.04),
                gable,
                &mut chance,
            );
        }
        2 => {
            scene
                .cuboid(around(0.07), (y - 0.08, y), (0.166, 0.176), THIRD, 0.002)
                .bevel = 0.002
        }
        // Vines over a frame of wood.
        3 => {
            for side in [-0.06, 0.06] {
                let xs = (x + side - 0.005, x + side + 0.005);
                scene.cuboid(xs, (y - 0.1, y - 0.09), (0.0, 0.165), 0xa8_7d50u32, 0.0);
            }
            for beam in 0..6 {
                let ys = (
                    y - 0.108 + f64::from(beam) * 0.02,
                    y - 0.102 + f64::from(beam) * 0.02,
                );
                scene.cuboid(around(0.074), ys, (0.165, 0.174), 0xa8_7d50u32, 0.0);
            }
        }
        _ => {}
    }
    scene.cuboid(around(0.05), (y - 0.05, y), (0.0, 0.016), CONCRETE, 0.002);
}

/// Everything around a house that differs: beds, pools, sheds, fences, trees.
fn garden(
    scene: &mut Scene,
    design: usize,
    flip: f64,
    (door, front): (f64, f64),
    chance: &mut Chance,
) {
    scene.paved(
        (door - 0.028, door + 0.028),
        (-0.6, front),
        PAVER,
        Some(0.05),
    );
    match design % 6 {
        0 => {
            for xs in [(-0.46, door - 0.045), (door + 0.045, 0.46)] {
                if xs.1 - xs.0 > 0.06 {
                    fence(scene, xs, -0.46);
                }
            }
        }
        1 => {
            for xs in [(-0.47, door - 0.05), (door + 0.05, 0.47)] {
                if xs.1 - xs.0 > 0.06 {
                    hedge(scene, xs, (-0.475, -0.435), 0.05, chance);
                }
            }
        }
        3 => {
            let edge = span(-0.47 * flip, -0.435 * flip);
            hedge(scene, edge, (-0.42, 0.46), 0.07, chance);
        }
        _ => {}
    }
    match design % 5 {
        0 => pool(scene, (-0.22 * flip, 0.385), (0.26, 0.11)),
        1 => garden_table(scene, (0.36 * flip, 0.38), DOORS[design % 10]),
        2 => {
            // A shed.
            let xs = span(-0.43 * flip, -0.29 * flip);
            scene.cuboid(xs, (0.33, 0.45), (0.0, 0.09), 0xb0_8a5cu32, 0.002);
            let gable = Gable {
                color: 0x7a_6a5e,
                wall: 0xb0_8a5c.into(),
                is_deep: false,
                over: 0.015,
            };
            gable_roof(scene, xs, (0.33, 0.45), (0.09, 0.045), gable, chance);
        }
        3 => {
            // Beds of vegetables.
            for row in 0..3 {
                let x = (-0.4 + f64::from(row) * 0.09) * flip;
                garden_bed(scene, (x - 0.028, x + 0.028), (0.32, 0.45), chance);
            }
        }
        _ => {
            // A trampoline.
            let at = |z| Spot(-0.32 * flip, 0.38, z);
            scene.rod(at(0.03), at(0.036), 0.075, 0x2f_6f9e, 20);
            scene.rod(at(0.036), at(0.038), 0.06, 0x2a_2e31u32, 20);
        }
    }
    let spots = [(-0.4, -0.34), (0.41, -0.35), (0.4, 0.4), (-0.42, 0.12)];
    for (at, (x, y)) in spots.into_iter().enumerate() {
        if (design + at) % 4 == 3 || (x * flip - door).abs() < 0.12 && y < 0.0 {
            continue;
        }
        let height = chance.between(0.26, 0.44);
        let kind = TREES[(design * 3 + at * 7) % 10];
        slim_tree(scene, (x * flip, y), height, kind, 0.85, chance);
    }
}

/// The shapes of houses: their parts for a flip of 1, and the one with the door.
fn house_parts(shape: usize, is_modern: bool, chance: &mut Chance) -> Vec<Part> {
    use Top::{Deep, Flat, Gable, Hip, Shed};
    let part = |xs: Span, ys: Span, top: f64, roof: Top| Part {
        xs,
        ys,
        top,
        roof: if is_modern { Flat } else { roof },
    };
    let grow = chance.between(-0.02, 0.02);
    match shape {
        0 => vec![part((-0.26 - grow, 0.2), (-0.12, 0.2), 0.32, Gable)],
        1 => vec![
            part((-0.32, 0.12 + grow), (-0.05, 0.22), 0.18, Gable),
            part((-0.32, -0.08), (-0.2, 0.02), 0.18, Deep),
        ],
        2 => vec![
            part((-0.3, 0.02), (-0.14, 0.2), 0.33, Hip),
            part((0.02, 0.32), (-0.06 + grow, 0.18), 0.18, Hip),
        ],
        3 => vec![
            part((-0.12, 0.12), (-0.18, 0.24), 0.33, Deep),
            part((-0.34, -0.12), (-0.02, 0.2 + grow), 0.17, Gable),
        ],
        4 => vec![part((-0.38, 0.36 + grow), (-0.08, 0.2), 0.165, Hip)],
        5 => vec![part((-0.16, 0.16 + grow), (-0.2, 0.22), 0.33, Deep)],
        6 => vec![
            part((-0.32, 0.04), (-0.1, 0.22), 0.32, Shed),
            part((0.04, 0.32), (-0.16, 0.12), 0.17, Shed),
        ],
        _ => vec![
            part((-0.3, -0.02), (-0.14, 0.22), 0.18, Deep),
            part((-0.02, 0.3), (-0.04 + grow, 0.22), 0.32, Gable),
        ],
    }
}

pub fn house(scene: &mut Scene, design: usize) {
    let mut chance = Chance::of("house", design);
    let chance = &mut chance;
    let flip = if design.is_multiple_of(2) { 1.0 } else { -1.0 };
    scene.lawn(1100 + design, 0.12);
    let shape = design % 8;
    let is_modern = design % 24 >= 16 && design % 3 != 1;
    let finish = [Siding, Brick, Matte][(design / 8 + design) % 3];
    let wall = finish.on(MAIN);
    let mut parts = house_parts(shape, is_modern, chance);
    for part in &mut parts {
        part.xs = mirrored(part.xs, flip);
    }
    // Shapes of the last kind have their door in the second part.
    let main = if shape == 7 { 1 } else { 0 };
    let (xs, front) = (parts[main].xs, parts[main].ys.0);
    let door = if shape == 1 {
        -0.19 * flip
    } else {
        middle(xs) - 0.03 * flip
    };
    let has_garage = matches!(shape, 2 | 6 | 7);
    for (at, part) in parts.iter().enumerate() {
        let wall = if at == 1 && design.is_multiple_of(3) {
            Matte.on(0xf1_ece0)
        } else {
            wall
        };
        covered(scene, part, wall, chance);
        let own_door = (at == main).then_some(door);
        if at != main && has_garage {
            let x = middle(part.xs);
            garage(scene, x, part.ys.0);
            scene.paved(
                (x - 0.078, x + 0.078),
                (-0.6, part.ys.0 + 0.02),
                CONCRETE,
                Some(0.15),
            );
            if !design.is_multiple_of(3) {
                let car = Car {
                    is_tall: design % 4 == 2,
                    color: PAINTS[(design * 7 + 3) % 10],
                    style: design,
                };
                car.park(scene, (x, -0.33), PI / 2.0, 0.66);
            }
        } else {
            glaze(scene, part, own_door, design % 4 == 1 && !is_modern);
        }
    }
    let porch = if is_modern {
        2
    } else {
        (design + design / 8) % 5
    };
    entrance(scene, door, front, porch, xs);
    if is_modern {
        // A second box on top, half as wide, and panels beside it.
        let part = &parts[main];
        if part.top < 0.25 {
            let xs = span(part.xs.0 * 0.9, middle(part.xs));
            let upper = Part {
                xs,
                ys: (part.ys.0 - 0.03, part.ys.1 - 0.05),
                top: part.top + 0.16,
                roof: Top::Flat,
            };
            scene.cuboid(
                upper.xs,
                upper.ys,
                (part.top + 0.02, upper.top),
                Matte.on(THIRD),
                0.002,
            );
            let pane = Wall::Front(upper.ys.0);
            let zs = (part.top + 0.05, upper.top - 0.02);
            pane.cuboid(scene, (xs.0 + 0.02, xs.1 - 0.02), zs, (0.0, 0.006), WINDOW);
            let roof = (
                (xs.0 - 0.015, xs.1 + 0.015),
                (upper.ys.0 - 0.03, upper.ys.1 + 0.015),
            );
            scene.cuboid(
                roof.0,
                roof.1,
                (upper.top, upper.top + 0.016),
                SECOND,
                0.003,
            );
        }
        for panel in 0..3 {
            let x = middle(parts[main].xs) + 0.02 + f64::from(panel) * 0.055;
            let z = parts[main].top + 0.024;
            scene.cuboid((x, x + 0.045), (0.06, 0.15), (z, z + 0.01), SOLAR, 0.001);
        }
    } else if design % 4 != 2 {
        let part = &parts[0];
        let rise = (part.xs.1 - part.xs.0).min(part.ys.1 - part.ys.0) * 0.5;
        let x = middle(part.xs) - 0.07 * flip;
        chimney(
            scene,
            (x, middle(part.ys) + 0.07),
            part.top + rise + 0.03,
            0xa9_604a,
        );
    }
    if design % 3 == 1 {
        let bed = span(xs.0 + 0.01, door - 0.06);
        if bed.1 - bed.0 > 0.06 {
            garden_bed(scene, bed, (front - 0.15, front - 0.115), chance);
        }
    }
    garden(scene, design, flip, (door, front - 0.05), chance);
}

/// How the walls of a larger design look.
fn face(kind: usize) -> Face {
    match kind {
        0 => Face::Windows {
            wall: Brick.on(MAIN),
            trim: 0xef_e6d0,
            step: 0.125,
            size: (0.055, 0.068),
        },
        1 => Face::Windows {
            wall: Matte.on(MAIN),
            trim: WHITE,
            step: 0.1,
            size: (0.062, 0.074),
        },
        2 => Face::Bands {
            band: Matte.on(MAIN),
            glass: Glass.on(0x5d_8ba6),
        },
        3 => Face::Glass {
            glass: Glass.on(MAIN),
            post: Paint::from(0xe8_ebe9),
            step: 0.07,
        },
        4 => Face::Glass {
            glass: Glass.on(0x6d_9bb3),
            post: Matte.on(MAIN),
            step: 0.046,
        },
        _ => Face::Windows {
            wall: Matte.on(MAIN),
            trim: SECOND,
            step: 0.15,
            size: (0.1, 0.07),
        },
    }
}

fn wall_of(face: Face) -> Paint {
    match face {
        Face::Windows { wall, .. } => wall,
        Face::Bands { band, .. } => band,
        Face::Glass { post, .. } => post,
    }
}

const fn mass(xs: Span, ys: Span, z: f64, floors: usize, floor: f64) -> Block {
    Block {
        xs,
        ys,
        z,
        floors,
        floor,
    }
}

/// Eight ways to put blocks together that have `floors` at most.
fn masses(kind: usize, floors: usize, floor: f64) -> Vec<Block> {
    let block = |xs: Span, ys: Span, from: usize, floors: usize| {
        mass(xs, ys, from as f64 * floor, floors.max(1), floor)
    };
    let third = (floors / 3).max(1);
    let most = floors - third.min(floors - 1);
    match kind {
        0 => vec![block((-0.36, 0.36), (-0.2, 0.18), 0, floors)],
        1 => vec![
            block((-0.38, 0.38), (0.02, 0.32), 0, floors),
            block((-0.38, -0.1), (-0.3, 0.02), 0, floors.saturating_sub(1)),
        ],
        // Terraces that step back.
        2 => vec![
            block((-0.38, 0.38), (-0.28, 0.3), 0, third),
            block((-0.3, 0.3), (-0.2, 0.28), third, third),
            block(
                (-0.2, 0.2),
                (-0.12, 0.26),
                2 * third,
                floors.saturating_sub(2 * third),
            ),
        ],
        3 => vec![
            block((-0.4, 0.4), (-0.3, 0.32), 0, 1),
            block((-0.22, 0.22), (-0.16, 0.2), 1, floors - 1),
        ],
        // Twins of different height.
        4 => vec![
            block((-0.4, -0.05), (-0.12, 0.28), 0, floors),
            block((0.05, 0.4), (-0.26, 0.14), 0, most),
            block((-0.05, 0.05), (-0.06, 0.1), 0, 1),
        ],
        // One across the other.
        5 => vec![
            block((-0.15, 0.15), (-0.32, 0.32), 0, floors),
            block((-0.38, 0.38), (-0.1, 0.18), 0, most),
        ],
        6 => vec![
            block((-0.4, 0.4), (0.12, 0.34), 0, floors),
            block((-0.4, -0.18), (-0.3, 0.12), 0, most),
            block((0.18, 0.4), (-0.3, 0.12), 0, most),
        ],
        // A block on top that is moved to one side.
        _ => vec![
            block((-0.34, 0.2), (-0.24, 0.22), 0, most),
            block((-0.2, 0.36), (-0.18, 0.26), most, floors - most),
        ],
    }
}

/// What is on a flat roof.
fn crown(scene: &mut Scene, block: &Block, kind: usize, wall: Paint, look: &mut Look) {
    let (top, x, y) = (block.top(), middle(block.xs), middle(block.ys));
    let (wide, deep) = (block.xs.1 - block.xs.0, block.ys.1 - block.ys.0);
    match kind {
        0 => {
            block.roof(scene, parapet(wall, 0.026));
            if wide > 0.3 && deep > 0.2 {
                roof_machines(scene, (x + wide * 0.18, y), top + 0.004, wall);
            }
        }
        1 => {
            block.roof(scene, parapet(wall, 0.03));
            let deck = (
                (block.xs.0 + 0.03, block.xs.1 - 0.03),
                (block.ys.0 + 0.03, block.ys.1 - 0.03),
            );
            scene.cuboid(deck.0, deck.1, (top, top + 0.008), 0x7f_a84bu32, 0.0);
            let first = scene.parts.len();
            garden_table(scene, (0.0, 0.0), DOORS[look.style % 10]);
            scene.place(first, Spot(x, y - deep * 0.12, top + 0.008), 0.0, 0.9);
            let xs = (deck.0.0, deck.0.1);
            planter(scene, xs, (deck.1.1 - 0.04, deck.1.1), top + 0.008, look);
        }
        2 => {
            block.roof(scene, parapet(wall, 0.024));
            for row in 0..((deep / 0.1) as usize).min(3) {
                let y = block.ys.0 + 0.05 + row as f64 * 0.09;
                for at in 0..((wide / 0.075) as usize).max(1) - 1 {
                    let x = block.xs.0 + 0.04 + at as f64 * 0.075;
                    let low = [Spot(x, y, top + 0.01), Spot(x + 0.062, y, top + 0.01)];
                    let high = [
                        Spot(x + 0.062, y + 0.05, top + 0.034),
                        Spot(x, y + 0.05, top + 0.034),
                    ];
                    scene.slab(&[low[0], low[1], high[0], high[1]], 0.004, SOLAR);
                }
            }
        }
        3 => {
            // An old tank for water on legs.
            block.roof(scene, parapet(wall, 0.026));
            for (dx, dy) in [(-0.03, -0.03), (0.03, -0.03), (0.03, 0.03), (-0.03, 0.03)] {
                let at = |z| Spot(x + dx, y + dy, z);
                scene.rod(at(top), at(top + 0.05), 0.005, 0x55_4a42u32, 6);
            }
            let at = |z| Spot(x, y, z);
            scene.rod(at(top + 0.05), at(top + 0.12), 0.047, 0xa8_7d50u32, 18);
            scene.cone(
                at(top + 0.12),
                at(top + 0.155),
                (0.052, 0.004),
                0x7a_5a40u32,
                18,
            );
        }
        4 => {
            block.roof(scene, parapet(wall, 0.03));
            let xs = (x - wide * 0.3, x + wide * 0.3);
            scene.cuboid(xs, (y - 0.05, y + 0.05), (top, top + 0.016), PAVER, 0.0);
            let water = (xs.0 + 0.012, xs.1 - 0.012);
            let zs = (top, top + 0.019);
            scene.cuboid(water, (y - 0.036, y + 0.036), zs, Water.on(0x45_b9d6), 0.0);
        }
        5 => {
            let over = (
                (block.xs.0 - 0.02, block.xs.1 + 0.02),
                (block.ys.0 - 0.02, block.ys.1 + 0.02),
            );
            scene.cuboid(over.0, over.1, (top, top + 0.016), SECOND, 0.004);
            scene.cuboid(block.xs, block.ys, (top + 0.014, top + 0.02), DECK, 0.0);
            cooler(scene, (x, y), top + 0.02);
        }
        6 => {
            let rise = wide.min(deep) * 0.36;
            hip_roof(
                scene,
                block.xs,
                block.ys,
                (top + 0.012, rise),
                (SECOND, 0.028),
                &mut look.chance,
            );
        }
        7 => {
            // A mast on a smaller floor.
            let inset = (
                (block.xs.0 + wide * 0.2, block.xs.1 - wide * 0.2),
                (block.ys.0 + deep * 0.2, block.ys.1 - deep * 0.2),
            );
            block.roof(scene, parapet(wall, 0.02));
            scene.cuboid(inset.0, inset.1, (top, top + 0.075), Satin.on(THIRD), 0.003);
            let at = |z| Spot(x, y, top + z);
            scene.cone(at(0.075), at(0.2), (0.009, 0.003), Metal.on(0xd5_dadb), 8);
            scene.ball(at(0.203), 0.006, 0.006, Glow.on(0xff_4a36));
        }
        _ => {
            block.roof(scene, parapet(wall, 0.02));
            let at = |z| Spot(x, y, top + z);
            let radius = wide.min(deep) * 0.38;
            scene.rod(at(0.004), at(0.022), radius, 0x6a_7074u32, 24);
            scene.rod(at(0.022), at(0.024), radius * 0.8, 0xf1_eee2u32, 24);
            scene.rod(at(0.024), at(0.0255), radius * 0.68, 0x6a_7074u32, 24);
            for dx in [-0.03, 0.03] {
                let xs = (x + dx - 0.007, x + dx + 0.007);
                scene.cuboid(xs, (y - 0.045, y + 0.045), (top, top + 0.027), WHITE, 0.0);
            }
            scene.cuboid(
                (x - 0.03, x + 0.03),
                (y - 0.007, y + 0.007),
                (top, top + 0.027),
                WHITE,
                0.0,
            );
        }
    }
}

/// The highest of all blocks at each place keep their roof, others would be inside.
fn build(scene: &mut Scene, blocks: &[Block], walls: Face, crowns: [usize; 2], look: &mut Look) {
    let highest = blocks.iter().map(Block::top).fold(0.0, f64::max);
    for block in blocks {
        block.build(scene, walls);
        let is_highest = (block.top() - highest).abs() < 1e-6;
        let crown_kind = crowns[usize::from(!is_highest)];
        crown(scene, block, crown_kind, wall_of(walls), look);
    }
}

fn balconies(scene: &mut Scene, block: &Block, columns: &[f64], width: f64) {
    let rail = Glass.on(0x9f_c6cf);
    for floor in 1..block.floors {
        let z = block.z + floor as f64 * block.floor + 0.012;
        for &x in columns {
            let across = (x - width / 2.0, x + width / 2.0);
            balcony(scene, Wall::Front(block.ys.0), across, z, 0.055, rail);
        }
    }
}

/// Homes of medium density.
pub fn flats(scene: &mut Scene, design: usize) {
    let mut look = look("flats", design);
    let flip = look.flip();
    scene.lawn(1200 + design, 0.05);
    let kinds = [
        (1, 0, 5),
        (3, 1, 1),
        (6, 0, 6),
        (2, 1, 1),
        (4, 0, 6),
        (5, 2, 2),
        (0, 5, 3),
        (7, 5, 1),
        (1, 1, 6),
        (0, 0, 6),
    ];
    let (kind, walls, roof) = kinds[design % 10];
    let floors = 4 + usize::from(design % 3 == 1);
    let mut blocks = masses(kind, floors, 0.118);
    for block in &mut blocks {
        block.xs = mirrored(block.xs, flip);
    }
    build(
        scene,
        &blocks,
        face(walls),
        [roof, if roof == 6 { 6 } else { 1 }],
        &mut look,
    );
    let lead = blocks[0];
    let (x, y) = (middle(lead.xs), lead.ys.0);
    scene.paved((-0.6, 0.6), (-0.6, -0.42), PAVER, Some(0.083));
    scene.paved((x - 0.04, x + 0.04), (-0.42, y), PAVER, Some(0.05));
    let wall = Wall::Front(y);
    wall.cuboid(
        scene,
        (x - 0.055, x + 0.055),
        (0.0, 0.112),
        (0.0, 0.012),
        THIRD,
    );
    wall.door(scene, x, 0.0, (0.06, 0.098), 0x3a_4a55, WHITE);
    if design.is_multiple_of(2) {
        let wide = lead.xs.1 - lead.xs.0;
        balconies(scene, &lead, &[x - wide * 0.3, x + wide * 0.3], 0.13);
    }
    if design.is_multiple_of(3) {
        garden_table(scene, (0.3 * flip, -0.36), DOORS[(design * 3) % 10]);
    }
    let places = [
        (-0.44, -0.37),
        (0.44, -0.37),
        (0.3 * flip, 0.42),
        (-0.14 * flip, 0.43),
    ];
    trees(scene, &mut look, &places, (0.26, 0.42));
}

/// Shops, offices and hotels of medium density.
pub fn store(scene: &mut Scene, design: usize) {
    let mut look = look("store", design);
    let flip = look.flip();
    scene.paved((-0.6, 0.6), (-0.6, 0.6), PAVER, Some(0.083));
    let kinds = [
        (0, 2, 7),
        (3, 3, 2),
        (2, 4, 1),
        (4, 1, 0),
        (6, 5, 3),
        (5, 3, 8),
        (7, 2, 4),
        (1, 0, 3),
        (3, 1, 5),
        (0, 4, 2),
    ];
    let (kind, walls, roof) = kinds[design % 10];
    let mut blocks = masses(kind, 4 + design % 2, 0.12);
    for block in &mut blocks {
        block.xs = mirrored(block.xs, flip);
    }
    build(scene, &blocks, face(walls), [roof, 1], &mut look);
    let front = blocks.iter().map(|it| it.ys.0).fold(f64::MAX, f64::min);
    for block in blocks
        .iter()
        .filter(|it| it.z == 0.0 && it.floor * it.floors as f64 > 0.05)
    {
        let (wall, xs) = (Wall::Front(block.ys.0), block.xs);
        let is_first = (block.ys.0 - front).abs() < 1e-6;
        if block.xs.1 - block.xs.0 < 0.15 {
            continue;
        }
        shopfront(
            scene,
            wall,
            (xs.0 + 0.015, xs.1 - 0.015),
            (0.0, 0.1),
            0x3a_4248,
            design.is_multiple_of(3),
        );
        if is_first && design.is_multiple_of(2) {
            awning(
                scene,
                (xs.0 + 0.01, xs.1 - 0.01),
                block.ys.0,
                0.112,
                THIRD,
                (0.055, 0.022),
            );
        } else {
            sign(
                scene,
                wall,
                (xs.0 + 0.03, xs.1 - 0.03),
                (0.1, 0.03),
                THIRD,
                7,
            );
        }
    }
    planter(
        scene,
        mirrored((0.2, 0.42), flip),
        (-0.46, -0.42),
        0.0,
        &mut look,
    );
    for at in 0..design % 4 {
        garden_table(
            scene,
            ((-0.36 + at as f64 * 0.12) * flip, -0.42),
            DOORS[design % 10],
        );
    }
    trees(
        scene,
        &mut look,
        &[(-0.44, 0.42), (0.44, 0.42), (0.03 * flip, -0.47)],
        (0.24, 0.36),
    );
}

/// Homes of high density.
pub fn tower(scene: &mut Scene, design: usize) {
    let mut look = look("tower", design);
    let flip = look.flip();
    scene.lawn(1300 + design, 0.0);
    scene.paved((-0.6, 0.6), (-0.6, -0.3), PAVER, Some(0.083));
    let kinds = [
        (3, 1, 4),
        (0, 1, 1),
        (4, 0, 3),
        (2, 2, 1),
        (5, 5, 2),
        (7, 3, 0),
        (3, 4, 7),
        (6, 0, 3),
        (1, 2, 4),
        (4, 5, 1),
    ];
    let (kind, walls, roof) = kinds[design % 10];
    let floors = 9 + design * 3 % 4;
    let mut blocks = masses(kind, floors, 0.114);
    for block in &mut blocks {
        block.xs = mirrored(block.xs, flip);
    }
    build(scene, &blocks, face(walls), [roof, 1], &mut look);
    let tall = blocks
        .iter()
        .max_by(|a, b| a.floors.cmp(&b.floors))
        .copied();
    let tall = tall.expect("there are some");
    let wide = tall.xs.1 - tall.xs.0;
    match design % 3 {
        0 => {
            let x = middle(tall.xs);
            balconies(
                scene,
                &tall,
                &[x - wide * 0.28, x + wide * 0.28],
                wide * 0.32,
            );
        }
        1 => {
            // Colored strips from the ground to the roof.
            for (wall, (from, to)) in tall.walls() {
                let u = from + (to - from) * 0.5;
                let zs = (tall.z, tall.top() + 0.02);
                wall.cuboid(scene, (u - 0.022, u + 0.022), zs, (0.0, 0.016), THIRD);
            }
        }
        _ => {}
    }
    let lead = blocks[0];
    let wall = Wall::Front(lead.ys.0);
    let x = middle(lead.xs);
    wall.cuboid(
        scene,
        (x - 0.07, x + 0.07),
        (0.0, 0.1),
        (0.0, 0.01),
        Glow.on(0xff_df9c),
    );
    let cover = ((x - 0.085, x + 0.085), (lead.ys.0 - 0.06, lead.ys.0));
    scene.cuboid(cover.0, cover.1, (0.104, 0.114), THIRD, 0.002);
    if design % 2 == 1 {
        pool(scene, (0.3 * flip, -0.42), (0.2, 0.08));
    }
    let places = [
        (-0.44, -0.4),
        (0.44 * flip, 0.43),
        (-0.3 * flip, 0.44),
        (0.1, 0.44),
    ];
    trees(scene, &mut look, &places, (0.28, 0.42));
}

/// Offices and hotels of high density.
pub fn office(scene: &mut Scene, design: usize) {
    let mut look = look("office", design);
    let flip = look.flip();
    scene.paved((-0.6, 0.6), (-0.6, 0.6), PAVER, Some(0.083));
    let kinds = [
        (2, 3, 7),
        (3, 4, 8),
        (4, 3, 2),
        (7, 2, 4),
        (0, 3, 7),
        (5, 4, 0),
        (2, 0, 7),
        (3, 2, 7),
        (4, 1, 8),
        (1, 3, 1),
    ];
    let (kind, walls, roof) = kinds[design % 10];
    let floors = 10 + design * 5 % 4;
    let mut blocks = masses(kind, floors, 0.112);
    for block in &mut blocks {
        block.xs = mirrored(block.xs, flip);
    }
    build(scene, &blocks, face(walls), [roof, 1], &mut look);
    let lead = blocks[0];
    let (wall, x) = (Wall::Front(lead.ys.0), middle(lead.xs));
    let half = (lead.xs.1 - lead.xs.0) * 0.36;
    wall.cuboid(
        scene,
        (x - half, x + half),
        (0.0, 0.1),
        (0.0, 0.01),
        Glow.on(0xff_e6b0),
    );
    for post in 0..5 {
        let u = x - half + half * 0.5 * f64::from(post);
        wall.cuboid(
            scene,
            (u - 0.004, u + 0.004),
            (0.0, 0.105),
            (0.0, 0.014),
            THIRD,
        );
    }
    sign(
        scene,
        wall,
        (x - half * 0.7, x + half * 0.7),
        (0.108, 0.03),
        THIRD,
        6,
    );
    match design % 3 {
        0 => {
            let at = |z| Spot(0.3 * flip, -0.42, z);
            scene.rod(at(0.0), at(0.018), 0.07, 0xb9_b1a3u32, 24);
            scene.rod(at(0.017), at(0.02), 0.06, Water.on(0x4f_b7d2), 24);
            scene.cone(at(0.01), at(0.06), (0.008, 0.016), 0xd9_d2c4u32, 12);
        }
        1 => {
            // Something that nobody understands, in steel.
            let at = |dx: f64, z: f64| Spot(0.3 * flip + dx, -0.42, z);
            scene.rod(at(0.0, 0.0), at(0.0, 0.02), 0.05, 0xb9_b1a3u32, 16);
            scene.ring(at(0.0, 0.09), 0.055, 0.011, Satin.on(THIRD));
        }
        _ => planter(
            scene,
            mirrored((0.16, 0.42), flip),
            (-0.45, -0.39),
            0.0,
            &mut look,
        ),
    }
    trees(
        scene,
        &mut look,
        &[(-0.44 * flip, -0.44), (0.45, 0.45), (-0.45, 0.45)],
        (0.26, 0.36),
    );
}

/// Shops of low density.
pub fn shop(scene: &mut Scene, design: usize) {
    let mut look = look("shop", design);
    let flip = look.flip();
    scene.paved(
        (-0.6, 0.6),
        (-0.6, 0.6),
        if design % 3 == 2 { ASPHALT } else { PAVER },
        Some(0.083),
    );
    let wall = [Brick, Matte, Siding][design % 3].on(MAIN);
    let chance = &mut Chance::of("shop roof", design);
    let glass = |scene: &mut Scene, xs: Span, y: f64, high: f64| {
        shopfront(
            scene,
            Wall::Front(y),
            xs,
            (0.012, high),
            0x3a_4248,
            design.is_multiple_of(2),
        );
    };
    match design % 6 {
        // A diner with a rounded roof and stools outside.
        0 => {
            let (xs, ys) = ((-0.36, 0.36), (-0.12, 0.2));
            scene.cuboid(xs, ys, (0.0, 0.16), Satin.on(MAIN), 0.02);
            glass(scene, (-0.33, 0.33), ys.0, 0.09);
            let line = ((-0.364, 0.364), (-0.124, 0.204));
            for z in [0.113, 0.128] {
                scene.cuboid(line.0, line.1, (z, z + 0.007), THIRD, 0.0);
            }
            scene.cuboid(
                (-0.34, 0.34),
                (-0.1, 0.18),
                (0.16, 0.185),
                Satin.on(SECOND),
                0.016,
            );
            sign(
                scene,
                Wall::Front(-0.1),
                (-0.2, 0.2),
                (0.185, 0.06),
                THIRD,
                5,
            );
        }
        // Two floors with a gable to the street.
        1 => {
            for (at, x) in [-0.24, 0.0, 0.24].into_iter().enumerate() {
                let xs = (x - 0.115, x + 0.115);
                let part = Part {
                    xs,
                    ys: (-0.2, 0.18),
                    top: if (at + design).is_multiple_of(2) {
                        0.27
                    } else {
                        0.23
                    },
                    roof: Top::Deep,
                };
                let paint = if at == 1 { Matte.on(0xf1_ece0) } else { wall };
                covered(scene, &part, paint, chance);
                glass(scene, (xs.0 + 0.012, xs.1 - 0.012), -0.2, 0.1);
                awning(scene, xs, -0.2, 0.125, THIRD, (0.05, 0.02));
                for dx in [-0.045, 0.045] {
                    Wall::Front(-0.2).window(scene, x + dx, 0.155, (0.045, 0.065), WHITE, None);
                    Wall::Back(0.18).window(scene, -x + dx, 0.155, (0.045, 0.065), WHITE, None);
                }
            }
        }
        // A market hall.
        2 => {
            let (xs, ys) = (mirrored((-0.4, 0.3), flip), (-0.02, 0.32));
            scene.cuboid(xs, ys, (0.0, 0.18), wall, 0.003);
            parapet_roof(scene, xs, ys, 0.18, parapet(wall, 0.03));
            glass(scene, (xs.0 + 0.04, xs.1 - 0.04), ys.0, 0.11);
            let board = (middle(xs) - 0.15, middle(xs) + 0.15);
            scene.cuboid(
                board,
                (ys.0 - 0.02, ys.0 + 0.02),
                (0.13, 0.27),
                THIRD,
                0.004,
            );
            sign(
                scene,
                Wall::Front(ys.0 - 0.02),
                (board.0 + 0.02, board.1 - 0.02),
                (0.17, 0.05),
                WHITE,
                6,
            );
            cooler(scene, (middle(xs) - 0.1, 0.2), 0.184);
            cooler(scene, (middle(xs) + 0.1, 0.2), 0.184);
            parking_lines(scene, (-0.42, 0.42), (-0.4, -0.2), 5);
            for at in 0..3 {
                let car = Car {
                    is_tall: at == 1,
                    color: PAINTS[(design + at * 3) % 10],
                    style: at,
                };
                car.park(scene, (-0.336 + at as f64 * 0.336, -0.3), PI / 2.0, 0.62);
            }
        }
        // Round, for flowers or coffee.
        3 => {
            let at = |z| Spot(-0.12 * flip, 0.0, z);
            scene.rod(at(0.0), at(0.16), 0.2, wall, 28);
            scene.rod(at(0.03), at(0.13), 0.202, WINDOW, 28);
            for post in 0..14 {
                let turn = f64::from(post) * PI / 7.0;
                let out = |z| at(z) + Spot(turn.cos() * 0.203, turn.sin() * 0.203, 0.0);
                scene.rod(out(0.0), out(0.16), 0.007, WHITE, 6);
            }
            scene.rod(at(0.16), at(0.172), 0.235, THIRD, 28);
            scene.cone(at(0.172), at(0.26), (0.225, 0.02), SECOND, 28);
            garden_table(scene, (0.24 * flip, -0.2), DOORS[design % 10]);
            garden_table(scene, (0.34 * flip, 0.02), DOORS[design % 10]);
            garden_table(scene, (0.22 * flip, 0.16), DOORS[design % 10]);
        }
        // Homes over a corner shop, with a hip roof.
        4 => {
            let part = Part {
                xs: (-0.3, 0.3),
                ys: (-0.22, 0.22),
                top: 0.36,
                roof: Top::Hip,
            };
            covered(scene, &part, wall, chance);
            glass(scene, (-0.28, 0.28), -0.22, 0.1);
            awning(scene, (-0.3, 0.3), -0.22, 0.13, THIRD, (0.06, 0.024));
            for (side, along) in [
                (Wall::Front(-0.22), (-0.3, 0.3)),
                (Wall::Back(0.22), (-0.3, 0.3)),
                (Wall::Right(0.3), (-0.22, 0.22)),
                (Wall::Left(-0.3), (-0.22, 0.22)),
            ] {
                windows(scene, side, along, &[0.16, 0.265], Some(10.0), false);
            }
        }
        // A bank with columns.
        _ => {
            let (xs, ys) = ((-0.27, 0.27), (-0.1, 0.24));
            scene.cuboid((-0.31, 0.31), (-0.24, 0.27), (0.0, 0.025), CONCRETE, 0.004);
            scene.cuboid(xs, ys, (0.02, 0.24), wall, 0.003);
            for column in 0..6 {
                let at = |z| Spot(-0.25 + f64::from(column) * 0.1, -0.18, z);
                scene.rod(at(0.025), at(0.235), 0.014, 0xf1_ece0u32, 14);
            }
            let gable = Gable {
                color: SECOND,
                wall: Matte.on(0xf1_ece0),
                is_deep: true,
                over: 0.02,
            };
            scene.cuboid(
                (-0.285, 0.285),
                (-0.2, 0.25),
                (0.235, 0.262),
                0xf1_ece0u32,
                0.003,
            );
            gable_roof(
                scene,
                (-0.28, 0.28),
                (-0.2, 0.24),
                (0.262, 0.1),
                gable,
                chance,
            );
            Wall::Front(ys.0).door(scene, 0.0, 0.025, (0.08, 0.15), THIRD, WHITE);
            for side in [Wall::Right(0.27), Wall::Left(-0.27)] {
                for u in [-0.02, 0.09, 0.19] {
                    let u = side.along(u);
                    side.window(scene, u, 0.09, (0.05, 0.1), WHITE, None);
                }
            }
        }
    }
    if design % 3 != 2 {
        planter(
            scene,
            mirrored((0.28, 0.44), flip),
            (-0.43, -0.39),
            0.0,
            &mut look,
        );
    }
    let places = [(-0.43, 0.42), (0.43, 0.41), (-0.44 * flip, -0.44)];
    trees(scene, &mut look, &places, (0.24, 0.36));
}

/// Industry of low density, or of medium density with `is_large`.
pub fn workshop(scene: &mut Scene, design: usize, is_large: bool) {
    let mut look = look(if is_large { "depot" } else { "workshop kit" }, design);
    let flip = look.flip();
    scene.lawn(1400 + design + if is_large { 50 } else { 0 }, 0.25);
    scene.paved((-0.46, 0.46), (-0.6, 0.45), 0xa6_a298, Some(0.23));
    let wall = [Brick, Satin, Matte, Satin][design % 4].on(MAIN);
    let high = if is_large { 0.3 } else { 0.2 };
    let xs = mirrored(
        if is_large {
            (-0.42, 0.24)
        } else {
            (-0.36, 0.14)
        },
        flip,
    );
    let ys = (-0.08, 0.36);
    scene.cuboid(xs, ys, (0.0, high), wall, 0.003);
    let (front, count) = (Wall::Front(ys.0), if is_large { 4 } else { 2 });
    for bay in 0..count {
        let (from, to) = Block::bay((xs.0 + 0.02, xs.1 - 0.02), count, bay);
        let color = if (bay + design).is_multiple_of(2) {
            THIRD
        } else {
            0xd9_dcd6
        };
        roll_door(scene, front, (from + 0.02, to - 0.02), (0.0, 0.125), color);
    }
    let zs = (high - 0.05, high - 0.02);
    for (side, (from, to)) in mass(xs, ys, 0.0, 1, high).walls() {
        side.cuboid(scene, (from + 0.02, to - 0.02), zs, (0.0, 0.005), WINDOW);
    }
    match design % 4 {
        // Vaults side by side.
        0 => {
            for bay in 0..3 {
                let (from, to) = Block::bay(xs, 3, bay);
                let (x, radius) = (middle((from, to)), (to - from) / 2.0);
                let at = |y| Spot(x, y, high - 0.01);
                scene.rod(
                    at(ys.0 - 0.012),
                    at(ys.1 + 0.012),
                    radius,
                    Satin.on(SECOND),
                    22,
                );
            }
        }
        1 => {
            let gable = Gable {
                color: SECOND,
                wall,
                is_deep: false,
                over: 0.02,
            };
            gable_roof(scene, xs, ys, (high, 0.1), gable, &mut look.chance);
        }
        // Lights between beams.
        2 => {
            parapet_roof(scene, xs, ys, high, parapet(wall, 0.022));
            for bay in 0..4 {
                let (from, to) = Block::bay((xs.0 + 0.03, xs.1 - 0.03), 4, bay);
                let zs = (high, high + 0.045);
                let y = (ys.0 + 0.05, ys.1 - 0.05);
                scene.cuboid((from + 0.014, to - 0.014), y, zs, WINDOW, 0.006);
            }
        }
        _ => {
            let (a, b) = xs;
            for bay in 0..3 {
                let (from, to) = Block::bay(ys, 3, bay);
                let cover = [
                    Spot(a - 0.01, from, high + 0.002),
                    Spot(b + 0.01, from, high + 0.002),
                    Spot(b + 0.01, to, high + 0.08),
                    Spot(a - 0.01, to, high + 0.08),
                ];
                scene.slab(&cover, 0.008, Satin.on(SECOND));
                let back = (to - 0.006, to);
                scene.cuboid((a, b), back, (high, high + 0.08), WINDOW, 0.0);
            }
        }
    }
    // An office at the side.
    let side = mirrored(if is_large { (0.24, 0.42) } else { (0.14, 0.36) }, flip);
    let office = mass(side, (-0.02, 0.24), 0.0, if is_large { 2 } else { 1 }, 0.12);
    office.build(scene, face(1 + design % 2));
    office.roof(scene, parapet(Matte.on(MAIN), 0.02));
    cooler(scene, (middle(side), 0.12), office.top() + 0.004);
    sign(
        scene,
        front,
        (xs.0 + 0.06, xs.1 - 0.06),
        (0.14, 0.035),
        THIRD,
        7,
    );
    let x = 0.33 * flip;
    match (design + usize::from(is_large)) % 4 {
        0 => trailer(scene, (x, -0.3), PI / 2.0, SECOND, Some(MAIN)),
        1 => {
            for (at, &color) in CONTAINERS.iter().take(3).enumerate() {
                let z = if at == 2 { 0.07 } else { 0.004 };
                container(scene, (x, -0.24 - 0.07 * (at % 2) as f64), z, color);
            }
        }
        2 => {
            tank(scene, (x - 0.02, -0.18), 0.055, (0.0, 0.2), 0xd9_dcd6);
            tank(
                scene,
                (x + 0.06 * flip, -0.31),
                0.045,
                (0.0, 0.15),
                0xd9_dcd6,
            );
        }
        _ => {
            for heap in 0..3 {
                let at = |z| Spot(x - 0.06 * flip + f64::from(heap) * 0.06, -0.3, z);
                let color = [0xc9_a06a, 0x8a_8f8c, 0x9a_6a4a][heap as usize];
                scene.cone(at(0.0), at(0.07), (0.05, 0.004), color as Rgb, 14);
            }
        }
    }
    trees(
        scene,
        &mut look,
        &[(-0.44 * flip, -0.4), (0.45 * flip, 0.44)],
        (0.24, 0.34),
    );
}

/// Industry of high density.
pub fn factory(scene: &mut Scene, design: usize) {
    let mut look = look("factory kit", design);
    let flip = look.flip();
    scene.lawn(1500 + design, 0.2);
    scene.paved((-0.47, 0.47), (-0.6, 0.47), 0x9c_9a92, Some(0.23));
    let wall = [Satin, Brick, Matte, Satin][design % 4].on(MAIN);
    let hall = mass(mirrored((-0.44, 0.1), flip), (-0.1, 0.38), 0.0, 3, 0.125);
    hall.build(scene, face([4, 0, 2, 5][design % 4]));
    hall.roof(scene, parapet(wall, 0.024));
    let top = hall.top() + 0.004;
    let at = |x: f64, y: f64, z: f64| (x * flip, y, z);
    match design % 4 {
        0 => {
            for x in [-0.34, -0.2, -0.06] {
                stack(scene, (x * flip, 0.28), 0.032, 1.0, 0xe9_e4d8, THIRD);
            }
        }
        1 => {
            let xs = mirrored((-0.4, -0.12), flip);
            scene.cuboid(xs, (0.08, 0.34), (top, top + 0.28), wall, 0.003);
            scene.cuboid(
                (xs.0 - 0.01, xs.1 + 0.01),
                (0.07, 0.35),
                (top + 0.28, top + 0.3),
                SECOND,
                0.003,
            );
            let pane = Wall::Front(0.08);
            let zs = (top + 0.05, top + 0.24);
            pane.cuboid(scene, (xs.0 + 0.03, xs.1 - 0.03), zs, (0.0, 0.005), WINDOW);
            stack(scene, (-0.0, 0.3), 0.035, 1.05, 0xb5_654c, WHITE);
        }
        // Wide towers that cool water.
        2 => {
            for (x, y) in [(-0.3, 0.2), (-0.06, 0.2)] {
                let at = |z| Spot(x * flip, y, z);
                scene.cone(at(top), at(top + 0.24), (0.115, 0.075), 0xe0_dcd2u32, 28);
                scene.cone(
                    at(top + 0.24),
                    at(top + 0.36),
                    (0.075, 0.09),
                    0xe0_dcd2u32,
                    28,
                );
                scene.rod(at(top + 0.355), at(top + 0.362), 0.082, 0x55_5d62u32, 28);
                scene.rod(at(top + 0.3), at(top + 0.32), 0.084, THIRD, 28);
            }
        }
        _ => {
            for x in [-0.36, -0.22, -0.08] {
                let at = |z| Spot(x * flip, 0.2, z);
                scene.rod(at(top), at(top + 0.3), 0.056, Satin.on(SECOND), 22);
                scene.cone(
                    at(top + 0.3),
                    at(top + 0.35),
                    (0.056, 0.012),
                    0xd9_dcd6u32,
                    22,
                );
            }
            let zs = (top + 0.35, top + 0.38);
            scene.cuboid(mirrored((-0.4, -0.04), flip), (0.18, 0.22), zs, THIRD, 0.0);
        }
    }
    // Tanks and pipes beside the hall.
    for (y, radius, high) in [(0.26, 0.09, 0.42), (0.02, 0.075, 0.3)] {
        tank(
            scene,
            (0.29 * flip, y),
            radius,
            (0.0, high),
            if design.is_multiple_of(2) {
                0xe9_e8e1
            } else {
                0xc9_d2d4
            },
        );
    }
    let color = THIRD;
    pipe(
        scene,
        &[
            at(0.29, 0.26, 0.46),
            at(0.29, 0.26, 0.5),
            at(0.04, 0.26, 0.5),
            at(0.04, 0.26, 0.37),
        ],
        0.011,
        color,
    );
    pipe(
        scene,
        &[
            at(0.29, 0.02, 0.32),
            at(0.29, 0.02, 0.35),
            at(0.29, 0.26, 0.35),
        ],
        0.01,
        color,
    );
    let front = Wall::Front(hall.ys.0);
    for bay in 0..3 {
        let (from, to) = Block::bay((hall.xs.0 + 0.03, hall.xs.1 - 0.03), 3, bay);
        roll_door(scene, front, (from + 0.02, to - 0.02), (0.0, 0.12), THIRD);
    }
    sign(
        scene,
        front,
        (hall.xs.0 + 0.1, hall.xs.1 - 0.1),
        (0.27, 0.045),
        THIRD,
        6,
    );
    trailer(
        scene,
        (0.2 * flip, -0.28),
        if design.is_multiple_of(2) { 0.0 } else { PI },
        SECOND,
        Some(MAIN),
    );
    if design.is_multiple_of(3) {
        for (level, &paint) in CONTAINERS.iter().take(2).enumerate() {
            container(
                scene,
                (-0.3 * flip, -0.3),
                0.004 + level as f64 * 0.067,
                paint,
            );
        }
    }
    plain_window(
        scene,
        front,
        middle(hall.xs),
        0.14,
        (0.2, 0.05),
        shade(0xff_ffff, 0.95),
    );
    trees(
        scene,
        &mut look,
        &[(0.45 * flip, -0.42), (-0.46, 0.45)],
        (0.24, 0.34),
    );
}
