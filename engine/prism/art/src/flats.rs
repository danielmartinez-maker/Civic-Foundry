//! Homes of medium and high density. They face south.

use crate::blocks::{
    Block, Face, Look, Parapet, balcony, mirrored, plain_window, planter, roof_machines, sign,
    trees,
};
use crate::color::Finish::{Brick, Glass, Matte, Water};
use crate::color::{Paint, Rgb, shade};
use crate::plants::hedge;
use crate::scene::{Dye, Gable, Scene, Spot, WHITE, Wall, gable_roof};
use crate::shops::{BRICKS, CREAM, SIGNS, awning, shopfront};
use crate::yard::{CONCRETE, DOORS, PAVER, ROOFS, WALLS, cooler, garden_table, pool};

const DECK: Rgb = 0xc4_beb1;

fn parapet(wall: Paint, cap: Rgb) -> Parapet {
    Parapet {
        wall,
        cap,
        height: 0.028,
        deck: DECK,
    }
}

/// Paving along the street, and a way to the door.
fn front(scene: &mut Scene, door: f64, to: f64) {
    scene.paved((-0.6, 0.6), (-0.6, -0.4), PAVER, Some(0.083));
    scene.paved((door - 0.05, door + 0.05), (-0.4, to), PAVER, Some(0.05));
}

/// Four narrow homes side by side, each in its own color.
pub fn rowhouses(scene: &mut Scene, style: usize) {
    const FLOOR: f64 = 0.125;
    let mut look = Look::new("rowhouse", style);
    let form = look.form;
    scene.lawn(700 + form, 0.1);
    scene.paved((-0.6, 0.6), (-0.6, -0.41), PAVER, Some(0.083));
    for home in 0..4 {
        let (from, to) = Block::bay((-0.46, 0.46), 4, home);
        let middle = f64::midpoint(from, to);
        let is_tall = (home + form).is_multiple_of(2);
        let number = style * 3 + home * 7;
        let walls = if (home + style).is_multiple_of(3) {
            Matte.on(WALLS[number % 10])
        } else {
            Brick.on(BRICKS[number % 10])
        };
        scene.dye(
            if home % 2 == 0 {
                Dye::Main
            } else {
                Dye::Second
            },
            walls,
        );
        let trim = if home % 2 == 0 { WHITE } else { CREAM };
        let block = Block {
            xs: (from + 0.001, to - 0.001),
            ys: (-0.2, 0.16),
            z: 0.035,
            floors: if is_tall { 3 } else { 2 },
            floor: FLOOR,
        };
        let (y0, y1, z, top) = (block.ys.0, block.ys.1, block.z, block.top());
        scene.cuboid(block.xs, block.ys, (0.0, z), 0xa9_a196u32, 0.0);
        scene.cuboid(block.xs, block.ys, (z, top), walls, 0.002);
        let (wall, back) = (Wall::Front(y0), Wall::Back(y1));
        let door = middle - 0.055;
        for floor in 0..block.floors {
            let z = z + floor as f64 * FLOOR + 0.035;
            for u in [-0.05, 0.05] {
                back.window(scene, -middle + u, z, (0.05, 0.065), trim, None);
            }
            if floor > 0 {
                wall.window(scene, door, z, (0.045, 0.068), trim, None);
            }
        }
        // A bay with windows on all of its sides.
        let bay = Block {
            xs: (middle, middle + 0.095),
            ys: (y0 - 0.035, y0),
            z: 0.0,
            floors: 1,
            floor: top - if is_tall { 0.02 } else { 0.0 },
        };
        scene.cuboid(bay.xs, bay.ys, (0.0, bay.top()), walls, 0.002);
        for floor in 0..block.floors {
            let z = z + floor as f64 * FLOOR + 0.035;
            for u in [-0.02, 0.022] {
                let u = f64::midpoint(bay.xs.0, bay.xs.1) + u;
                plain_window(scene, Wall::Front(bay.ys.0), u, z, (0.028, 0.068), trim);
            }
            let u = f64::midpoint(bay.ys.0, bay.ys.1);
            plain_window(scene, Wall::Right(bay.xs.1), u, z, (0.018, 0.068), trim);
            plain_window(scene, Wall::Left(bay.xs.0), -u, z, (0.018, 0.068), trim);
        }
        // Stairs up to the door.
        let color = DOORS[(number + 1) % 10];
        wall.door(scene, door, z, (0.05, 0.107), color, trim);
        for step in 0..3 {
            let step = f64::from(step);
            let (xs, ys) = (
                (door - 0.032, door + 0.032),
                (y0 - 0.075 + step * 0.022, y0),
            );
            scene.cuboid(xs, ys, (0.0, 0.0117 * (step + 1.0)), 0xc9_c2b4u32, 0.0);
        }
        if is_tall {
            // Slates between two walls that stick out.
            let gable = Gable {
                color: ROOFS[(number + 2) % 10],
                wall: walls,
                is_deep: false,
                over: 0.02,
            };
            gable_roof(
                scene,
                block.xs,
                block.ys,
                (top, 0.12),
                gable,
                &mut look.chance,
            );
        } else {
            block.roof(scene, parapet(walls, trim));
            let zs = (top - 0.006, top + 0.02);
            wall.cuboid(scene, block.xs, zs, (0.0, 0.016), trim);
            cooler(scene, (middle, 0.05), top + 0.004);
        }
        // A garden in front and one in the back.
        let hedge_xs = (middle + 0.0, to - 0.015);
        hedge(scene, hedge_xs, (-0.375, -0.35), 0.032, &mut look.chance);
        scene.paved((door - 0.026, door + 0.026), (-0.41, y0), PAVER, Some(0.05));
        scene.paved((from + 0.02, to - 0.02), (y1, y1 + 0.075), CONCRETE, None);
        if home < 3 {
            let fence = ((to - 0.003, to + 0.003), (y1, 0.46));
            scene.cuboid(fence.0, fence.1, (0.0, 0.05), 0xb8_936bu32, 0.0);
        }
    }
    let places = [(-0.36, 0.38), (-0.12, 0.36), (0.13, 0.39), (0.35, 0.36)];
    trees(scene, &mut look, &places, (0.26, 0.38));
    trees(
        scene,
        &mut look,
        &[(-0.34, -0.44), (0.12, -0.44)],
        (0.28, 0.32),
    );
}

/// Four floors around one flight of stairs.
pub fn walkup(scene: &mut Scene, style: usize) {
    let mut look = Look::new("walkup", style);
    let flip = look.flip();
    scene.lawn(710 + look.form, 0.05);
    let walls = Brick.on(BRICKS[(style * 3 + 1) % 10]);
    let accent = look.color(&[0x3f_6f86, 0xc9_7a3f, 0x4f_7f5a, 0x9a_4a4a, 0x5a_5f8a]);
    scene.dye(Dye::Main, walls);
    scene.dye(Dye::Third, accent);
    front(scene, 0.0, -0.2);
    let block = Block {
        xs: (-0.38, 0.38),
        ys: (-0.2, 0.17),
        z: 0.0,
        floors: 4,
        floor: 0.12,
    };
    let face = Face::Windows {
        wall: walls,
        trim: CREAM,
        step: 0.127,
        size: (0.055, 0.068),
    };
    block.build(scene, face);
    let (y0, top) = (block.ys.0, block.top());
    block.roof(scene, parapet(walls, CREAM));
    // The stairs are behind glass between two colored strips.
    let wall = Wall::Front(y0);
    let hall = (y0 - 0.03, y0 + 0.02);
    scene.cuboid(
        (-0.075, 0.075),
        hall,
        (0.0, top + 0.05),
        Matte.on(accent),
        0.002,
    );
    let glass = Wall::Front(hall.0);
    let zs = (0.125, top + 0.02);
    glass.cuboid(
        scene,
        (-0.045, 0.045),
        zs,
        (0.0, 0.004),
        Glass.on(0x7f_abc0),
    );
    for floor in 1..5 {
        let z = f64::from(floor) * 0.12;
        glass.cuboid(scene, (-0.045, 0.045), (z, z + 0.008), (0.0, 0.007), WHITE);
    }
    glass.door(scene, 0.0, 0.0, (0.06, 0.107), DOORS[style], WHITE);
    scene.cuboid(
        (-0.06, 0.06),
        (hall.0 - 0.05, hall.0),
        (0.108, 0.116),
        WHITE,
        0.002,
    );
    let rail = Paint::from(shade(accent, 0.9));
    for floor in 1..4 {
        let z = f64::from(floor) * 0.12 + 0.012;
        for side in [-1.0, 1.0] {
            let across = mirrored((0.13, 0.25), side);
            balcony(scene, wall, across, z, 0.065, rail);
            let across = mirrored((0.05, 0.19), side);
            balcony(scene, Wall::Back(block.ys.1), across, z, 0.055, rail);
        }
    }
    let band = (0.118, 0.127);
    for (wall, along) in block.walls() {
        wall.cuboid(scene, along, band, (0.0, 0.008), CREAM);
    }
    roof_machines(scene, (0.2 * flip, 0.05), top + 0.004, walls);
    cooler(scene, (-0.22 * flip, 0.03), top + 0.004);
    for side in [-1.0, 1.0] {
        let xs = mirrored((0.1, 0.38), side);
        hedge(scene, xs, (-0.285, -0.255), 0.035, &mut look.chance);
    }
    scene.paved(mirrored((0.05, 0.3), flip), (0.24, 0.44), PAVER, Some(0.05));
    garden_table(scene, (0.12 * flip, 0.34), accent);
    garden_table(scene, (0.24 * flip, 0.36), accent);
    let places = [
        (-0.42, -0.36),
        (0.42, -0.36),
        (-0.36 * flip, 0.36),
        (-0.12 * flip, 0.39),
    ];
    trees(scene, &mut look, &places, (0.34, 0.46));
}

/// Three wings around a garden that is open to the street.
pub fn courtyard(scene: &mut Scene, style: usize) {
    let mut look = Look::new("courtyard", style);
    let flip = look.flip();
    scene.lawn(720 + look.form, 0.05);
    let walls = Matte.on(look.color(&[0xf1_e4c8, 0xe3_b28f, 0xc8_d3bf, 0xf0_ece0, 0xd9_a58a]));
    let base = Brick.on(BRICKS[(style * 3 + 2) % 10]);
    let roof = look.color(&[0xa3_553f, 0x5b_6357, 0x7a_4f43, 0x4f_5b6b, 0x8c_5a3e]);
    scene.dye(Dye::Main, walls);
    scene.dye(Dye::Second, roof);
    scene.dye(Dye::Third, base);
    front(scene, 0.0, 0.1);
    let floors = 4;
    let wings = [
        ((-0.44, 0.44), (0.1, 0.36)),
        ((-0.44, -0.2), (-0.3, 0.1)),
        ((0.2, 0.44), (-0.3, 0.1)),
    ];
    for (at, (xs, ys)) in wings.into_iter().enumerate() {
        let is_low = at > 0 && (at == 1) == (flip > 0.0);
        let ground = Block {
            xs,
            ys,
            z: 0.0,
            floors: 1,
            floor: 0.12,
        };
        let upper = Block {
            z: 0.12,
            floors: if is_low { floors - 2 } else { floors - 1 },
            ..ground
        };
        for (block, wall) in [(ground, base), (upper, walls)] {
            let face = Face::Windows {
                wall,
                trim: WHITE,
                step: 0.11,
                size: (0.05, 0.066),
            };
            block.build(scene, face);
        }
        let top = upper.top();
        // Eaves all around, with a flat middle.
        let over = ((xs.0 - 0.025, xs.1 + 0.025), (ys.0 - 0.025, ys.1 + 0.025));
        scene.cuboid(over.0, over.1, (top, top + 0.018), roof, 0.004);
        scene.cuboid(xs, ys, (top + 0.018, top + 0.022), DECK, 0.0);
        let middle = (f64::midpoint(xs.0, xs.1), f64::midpoint(ys.0, ys.1));
        if is_low {
            // A terrace for all.
            let deck = ((xs.0 + 0.02, xs.1 - 0.02), (ys.0 + 0.02, ys.1 - 0.02));
            scene.cuboid(deck.0, deck.1, (top + 0.02, top + 0.026), 0xc9_a97fu32, 0.0);
            let first = scene.parts.len();
            garden_table(scene, (0.0, 0.0), SIGNS[style]);
            scene.place(
                first,
                Spot(middle.0, middle.1 - 0.08, top + 0.026),
                0.0,
                1.0,
            );
            let xs = (deck.0.0, deck.0.1);
            planter(
                scene,
                xs,
                (deck.1.0, deck.1.0 + 0.04),
                top + 0.026,
                &mut look,
            );
        } else if at == 0 {
            roof_machines(scene, (0.05, middle.1), top + 0.022, walls);
        } else {
            cooler(scene, middle, top + 0.022);
        }
    }
    let rail = Paint::from(0x55_5d62);
    for floor in 1..3 {
        let z = f64::from(floor) * 0.12 + 0.012;
        for side in [-1.0, 1.0] {
            let across = mirrored((0.26, 0.38), side);
            balcony(scene, Wall::Front(-0.3), across, z, 0.05, rail);
        }
        balcony(scene, Wall::Front(0.1), (-0.06, 0.06), z, 0.05, rail);
    }
    Wall::Front(0.1).door(scene, 0.0, 0.0, (0.07, 0.107), DOORS[style], WHITE);
    // The garden with a fountain.
    let at = |z| Spot(0.0, -0.12, z);
    scene.paved((-0.12, 0.12), (-0.22, -0.02), PAVER, Some(0.04));
    scene.rod(at(0.0), at(0.02), 0.06, 0xb9_b1a3u32, 20);
    scene.rod(at(0.019), at(0.022), 0.05, Water.on(0x4f_b7d2), 20);
    scene.cone(at(0.01), at(0.055), (0.012, 0.018), 0xd9_d2c4u32, 10);
    for side in [-1.0, 1.0] {
        let xs = mirrored((0.07, 0.17), side);
        hedge(scene, xs, (-0.32, -0.295), 0.035, &mut look.chance);
        planter(
            scene,
            mirrored((0.13, 0.17), side),
            (-0.2, -0.04),
            0.0,
            &mut look,
        );
    }
    let places = [
        (-0.13, 0.03),
        (0.13, 0.03),
        (-0.44, -0.42),
        (0.44, -0.42),
        (-0.2, 0.44),
        (0.22, 0.44),
    ];
    trees(scene, &mut look, &places, (0.24, 0.32));
}

/// A long high-rise with balconies along both sides.
pub fn slab(scene: &mut Scene, style: usize) {
    const FLOOR: f64 = 0.098;
    let mut look = Look::new("slab", style);
    let flip = look.flip();
    scene.lawn(730 + look.form, 0.05);
    let walls = Matte.on(look.color(&[0xf3_efe4, 0xe9_d9bd, 0xd3_dde0, 0xf0_e2d2, 0xe6_e8e2]));
    let accent = look.color(&[0xd9_6a3f, 0x3f_7f93, 0xe0_a83a, 0x6f_9a55, 0xb5_4f5c]);
    scene.dye(Dye::Main, walls);
    scene.dye(Dye::Third, accent);
    front(scene, 0.0, -0.13);
    // A glass hall on the ground.
    let hall = Block {
        xs: (-0.38, 0.38),
        ys: (-0.13, 0.13),
        z: 0.0,
        floors: 1,
        floor: 0.13,
    };
    let glass = Face::Glass {
        glass: Glass.on(0x74_a3b8),
        post: Paint::from(0xe2_dfd4),
        step: 0.075,
    };
    hall.build(scene, glass);
    let block = Block {
        xs: (-0.42, 0.42),
        ys: (-0.15, 0.15),
        z: 0.13,
        floors: if look.form == 0 { 9 } else { 8 },
        floor: FLOOR,
    };
    let face = Face::Windows {
        wall: walls,
        trim: WHITE,
        step: 0.105,
        size: (0.07, 0.058),
    };
    block.build(scene, face);
    let top = block.top();
    let rail = Glass.on(0x9f_c6cf);
    for (wall, along) in [block.walls()[0], block.walls()[2]] {
        for floor in 0..block.floors {
            let z = block.z + floor as f64 * FLOOR + 0.008;
            for bay in 0..4 {
                let (from, to) = Block::bay(along, 4, bay);
                balcony(scene, wall, (from + 0.014, to - 0.014), z, 0.042, rail);
            }
        }
        for edge in 0..=4 {
            let u = along.0 + f64::from(edge) * (along.1 - along.0) / 4.0;
            let across = (u - 0.007, u + 0.007);
            wall.cuboid(scene, across, (block.z, top), (0.0, 0.046), walls);
        }
    }
    // A strip of color up the narrow sides.
    for (wall, _) in [block.walls()[1], block.walls()[3]] {
        let zs = (0.0, top + 0.05);
        wall.cuboid(scene, (-0.035, 0.035), zs, (0.0, 0.03), accent);
    }
    block.roof(scene, parapet(walls, WHITE));
    roof_machines(scene, (0.12 * flip, 0.0), top + 0.004, accent);
    cooler(scene, (-0.2 * flip, 0.03), top + 0.004);
    cooler(scene, (-0.32 * flip, 0.0), top + 0.004);
    scene.cuboid((-0.09, 0.09), (-0.25, -0.13), (0.105, 0.115), accent, 0.002);
    for x in [-0.075, 0.075] {
        scene.rod(Spot(x, -0.24, 0.0), Spot(x, -0.24, 0.105), 0.005, WHITE, 8);
    }
    pool(scene, (0.2 * flip, 0.33), (0.24, 0.11));
    garden_table(scene, (-0.03 * flip, 0.33), accent);
    for side in [-1.0, 1.0] {
        planter(
            scene,
            mirrored((0.14, 0.36), side),
            (-0.33, -0.285),
            0.0,
            &mut look,
        );
    }
    let places = [
        (-0.42, -0.37),
        (0.42, -0.37),
        (-0.36 * flip, 0.37),
        (-0.2 * flip, 0.4),
    ];
    trees(scene, &mut look, &places, (0.34, 0.46));
}

/// A tower on a wide base with shops and a garden on its roof.
pub fn podium(scene: &mut Scene, style: usize) {
    let mut look = Look::new("podium", style);
    let flip = look.flip();
    scene.paved((-0.6, 0.6), (-0.6, 0.6), PAVER, Some(0.083));
    let brick = Brick.on(BRICKS[(style * 3) % 10]);
    let color = SIGNS[style * 2 % 10];
    scene.dye(Dye::Second, brick);
    scene.dye(Dye::Third, color);
    let base = Block {
        xs: (-0.42, 0.42),
        ys: (-0.32, 0.36),
        z: 0.0,
        floors: 2,
        floor: 0.13,
    };
    let face = Face::Windows {
        wall: brick,
        trim: CREAM,
        step: 0.12,
        size: (0.07, 0.07),
    };
    Block {
        z: 0.13,
        floors: 1,
        ..base
    }
    .build(scene, face);
    scene.cuboid(base.xs, base.ys, (0.0, 0.13), brick, 0.002);
    for (wall, along) in base.walls() {
        for bay in 0..3 {
            let (from, to) = Block::bay(along, 3, bay);
            let is_lit = bay == 1;
            shopfront(
                scene,
                wall,
                (from + 0.02, to - 0.02),
                (0.006, 0.1),
                0x3a_4247,
                is_lit,
            );
        }
        wall.cuboid(scene, along, (0.122, 0.136), (0.0, 0.012), CREAM);
    }
    for bay in 0..3 {
        let (from, to) = Block::bay(base.xs, 3, bay);
        let color = SIGNS[(style * 2 + bay * 3) % 10];
        awning(
            scene,
            (from + 0.02, to - 0.02),
            base.ys.0,
            0.124,
            color,
            (0.05, 0.028),
        );
    }
    let deck = base.top();
    base.roof(scene, parapet(brick, CREAM));
    let tower = Block {
        xs: mirrored((-0.12, 0.36), flip),
        ys: (-0.18, 0.28),
        z: deck,
        floors: if look.form == 0 { 9 } else { 8 },
        floor: 0.096,
    };
    let walls = Matte.on(look.color(&[0xef_e6d3, 0xd2_dadb, 0xe8_c9a8, 0xf4_f0e6, 0xc4_cfc4]));
    scene.dye(Dye::Main, walls);
    let face = Face::Windows {
        wall: walls,
        trim: shade(walls.color, 0.85),
        step: 0.08,
        size: (0.05, 0.06),
    };
    tower.build(scene, face);
    let top = tower.top();
    let rail = Glass.on(0x9f_c6cf);
    for (wall, along) in tower.walls() {
        // Balconies at both ends of each side.
        for floor in 1..tower.floors {
            let z = tower.z + floor as f64 * tower.floor + 0.006;
            let (a, b) = along;
            balcony(scene, wall, (a + 0.01, a + 0.11), z, 0.036, rail);
            balcony(scene, wall, (b - 0.11, b - 0.01), z, 0.036, rail);
        }
        let middle = f64::midpoint(along.0, along.1);
        let strip = (middle - 0.045, middle + 0.045);
        wall.cuboid(
            scene,
            strip,
            (deck, top + 0.03),
            (0.0, 0.01),
            Glass.on(0x5d_94b3),
        );
        for floor in 1..=tower.floors {
            let z = tower.z + floor as f64 * tower.floor;
            wall.cuboid(scene, strip, (z - 0.004, z + 0.004), (0.0, 0.013), color);
        }
    }
    tower.roof(scene, parapet(walls, WHITE));
    let middle = f64::midpoint(tower.xs.0, tower.xs.1);
    roof_machines(scene, (middle + 0.05, 0.08), top + 0.004, color);
    // The garden on the roof of the shops.
    let grass = (mirrored((-0.39, -0.16), flip), (-0.28, 0.32));
    scene.cuboid(
        grass.0,
        grass.1,
        (deck + 0.004, deck + 0.012),
        0x7f_a84bu32,
        0.0,
    );
    let first = scene.parts.len();
    trees(
        scene,
        &mut look,
        &[(-0.27, -0.18), (-0.28, 0.24)],
        (0.2, 0.24),
    );
    garden_table(scene, (-0.27, 0.03), color);
    for part in &mut scene.parts[first..] {
        for corner in &mut part.corners {
            corner.2 += deck + 0.01;
        }
    }
    if flip < 0.0 {
        for part in &mut scene.parts[first..] {
            for corner in &mut part.corners {
                corner.0 += 0.55;
            }
        }
    }
    let street = [(-0.42, -0.42), (-0.14, -0.43), (0.14, -0.43), (0.42, -0.42)];
    trees(scene, &mut look, &street, (0.27, 0.31));
}

/// A slim tower with rounded balconies at its corners.
pub fn tower(scene: &mut Scene, style: usize) {
    const FLOOR: f64 = 0.096;
    let mut look = Look::new("tower", style);
    let flip = look.flip();
    scene.lawn(740 + look.form, 0.0);
    front(scene, 0.0, -0.2);
    scene.paved((-0.3, 0.3), (-0.3, 0.3), PAVER, Some(0.05));
    let glass = Glass.on(look.color(&[0x5d_94b3, 0x6a_a39c, 0x7f_98b8, 0x58_8a9c, 0x84_a7a0]));
    let accent = look.color(&[0xc9_8a4a, 0x8a_5a3c, 0x4d_6f80, 0xb0_5a48, 0x6b_7a5a]);
    scene.dye(Dye::Main, glass);
    scene.dye(Dye::Third, accent);
    let block = Block {
        xs: (-0.22, 0.22),
        ys: (-0.22, 0.22),
        z: 0.0,
        floors: if look.form == 0 { 12 } else { 11 },
        floor: FLOOR,
    };
    let face = Face::Glass {
        glass,
        post: Paint::from(0xe9_e6dc),
        step: 0.073,
    };
    block.build(scene, face);
    let top = block.top();
    for floor in 1..=block.floors {
        let z = floor as f64 * FLOOR;
        // Slabs that grow and shrink like a wave on the way up.
        let wave = 0.018 * (floor as f64 * 0.75 + look.form as f64).sin();
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let at = |z: f64| Spot(x * 0.165, y * 0.165, z);
            let radius = 0.105 + wave * x * y;
            scene.rod(at(z - 0.009), at(z), radius, WHITE, 24);
            if floor < block.floors {
                scene.rod(at(z), at(z + 0.03), radius - 0.003, Glass.on(0xa9_ccd3), 24);
                scene.rod(at(z + 0.03), at(z + 0.033), radius - 0.002, WHITE, 24);
            }
        }
        let wide = (-0.232, 0.232);
        scene.cuboid(wide, wide, (z - 0.009, z), WHITE, 0.002);
    }
    for (wall, _) in block.walls() {
        let zs = (0.0, top + 0.04);
        wall.cuboid(scene, (-0.026, 0.026), zs, (0.0, 0.018), accent);
    }
    let crown = ((-0.15, 0.15), (-0.15, 0.15));
    scene.cuboid(crown.0, crown.1, (top, top + 0.085), accent, 0.003);
    let lid = ((-0.17, 0.17), (-0.17, 0.17));
    scene.cuboid(lid.0, lid.1, (top + 0.085, top + 0.096), WHITE, 0.003);
    cooler(scene, (0.03, 0.0), top + 0.096);
    // A low entrance with a sign.
    let hall = Block {
        xs: (-0.12, 0.12),
        ys: (-0.3, -0.2),
        z: 0.0,
        floors: 1,
        floor: 0.115,
    };
    hall.build(scene, face);
    scene.cuboid((-0.14, 0.14), (-0.34, -0.2), (0.115, 0.127), WHITE, 0.003);
    let across = (-0.07, 0.07);
    sign(scene, Wall::Front(-0.32), across, (0.128, 0.03), accent, 5);
    pool(scene, (0.27 * flip, 0.37), (0.2, 0.09));
    for side in [-1.0, 1.0] {
        planter(
            scene,
            mirrored((0.17, 0.4), side),
            (-0.36, -0.315),
            0.0,
            &mut look,
        );
    }
    let places = [
        (-0.42, -0.42),
        (0.42, -0.42),
        (-0.38 * flip, 0.38),
        (-0.16 * flip, 0.41),
        (0.42, 0.12),
        (-0.42, 0.1),
    ];
    trees(scene, &mut look, &places, (0.32, 0.42));
}
