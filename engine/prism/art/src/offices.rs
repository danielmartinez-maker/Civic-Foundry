//! Shops, offices and hotels of medium and high density. They face south.

use crate::blocks::{
    Block, Face, Look, Parapet, balcony, mirrored, parking_lines, planter, roof_machines, sign,
    trees,
};
use crate::cars::{Car, PAINTS};
use crate::color::Finish::{Brick, Glass, Glow, Matte, Metal, Satin, Water};
use crate::color::{Paint, Rgb, shade};
use crate::scene::{Dye, Scene, Spot, WHITE, Wall};
use crate::shops::{BRICKS, CREAM, SIGNS, awning, shopfront};
use crate::yard::{PAVER, cooler, garden_table, pool};
use std::f64::consts::PI;

const DECK: Rgb = 0xbd_b8ac;
const GLASS: [Rgb; 5] = [0x5d_94b3, 0x6a_a39c, 0x7f_98b8, 0x4f_8aa6, 0x86_a9a8];

fn parapet(wall: Paint, cap: Rgb) -> Parapet {
    Parapet {
        wall,
        cap,
        height: 0.026,
        deck: DECK,
    }
}

fn plaza(scene: &mut Scene) {
    scene.paved((-0.6, 0.6), (-0.6, 0.6), PAVER, Some(0.083));
}

fn fountain(scene: &mut Scene, (x, y): (f64, f64), radius: f64) {
    let at = |z| Spot(x, y, z);
    scene.rod(at(0.0), at(0.018), radius, 0xb9_b1a3u32, 24);
    scene.rod(at(0.017), at(0.02), radius * 0.86, Water.on(0x4f_b7d2), 24);
    scene.cone(
        at(0.01),
        at(0.06),
        (radius * 0.12, radius * 0.24),
        0xd9_d2c4u32,
        12,
    );
}

/// Shops below three floors of offices, around a whole block.
pub fn block(scene: &mut Scene, style: usize) {
    let mut look = Look::new("block", style);
    let flip = look.flip();
    plaza(scene);
    let brick = Brick.on(BRICKS[(style * 3 + 4) % 10]);
    let other = Matte.on(look.color(&[0xf0_e6cf, 0xd9_e0dc, 0xe8_cfae, 0xf4_efe4, 0xcb_d6d3]));
    scene.dye(Dye::Second, brick);
    scene.dye(Dye::Main, other);
    // Two houses that share a wall, one of them higher.
    let parts = [
        (mirrored((-0.44, 0.06), flip), 3, brick, CREAM),
        (mirrored((0.06, 0.44), flip), 4, other, WHITE),
    ];
    for (at, (xs, floors, wall, trim)) in parts.into_iter().enumerate() {
        let ground = Block {
            xs,
            ys: (-0.3, 0.3),
            z: 0.0,
            floors: 1,
            floor: 0.15,
        };
        scene.cuboid(ground.xs, ground.ys, (0.0, 0.15), wall, 0.002);
        let upper = Block {
            z: 0.15,
            floors,
            floor: 0.125,
            ..ground
        };
        let face = Face::Windows {
            wall,
            trim,
            step: 0.1,
            size: (0.056, 0.074),
        };
        upper.build(scene, face);
        let top = upper.top();
        for (side, (wall, along)) in ground.walls().into_iter().enumerate() {
            let count = ((along.1 - along.0) / 0.2).round().max(1.0) as usize;
            for bay in 0..count {
                let (from, to) = Block::bay(along, count, bay);
                let across = (from + 0.016, to - 0.016);
                shopfront(
                    scene,
                    wall,
                    across,
                    (0.006, 0.118),
                    0x35_3d42,
                    (bay + at) % 3 == 1,
                );
                if side == 0 {
                    let color = SIGNS[(style * 3 + bay * 2 + at * 5) % 10];
                    awning(scene, across, ground.ys.0, 0.138, color, (0.055, 0.03));
                }
            }
            wall.cuboid(scene, along, (0.142, 0.158), (0.0, 0.012), trim);
            wall.cuboid(scene, along, (top - 0.004, top + 0.018), (0.0, 0.016), trim);
        }
        upper.roof(scene, parapet(wall, trim));
        let middle = f64::midpoint(xs.0, xs.1);
        roof_machines(scene, (middle + 0.05, 0.12), top + 0.004, wall);
        cooler(scene, (middle - 0.06, -0.1), top + 0.004);
        cooler(scene, (middle + 0.08, -0.1), top + 0.004);
    }
    let color = SIGNS[style * 3 % 10];
    let across = mirrored((-0.34, -0.06), flip);
    sign(scene, Wall::Front(-0.3), across, (0.166, 0.034), color, 7);
    // An advertisement on the wall above the lower roof.
    let wall = if flip > 0.0 {
        Wall::Left(0.06)
    } else {
        Wall::Right(-0.06)
    };
    let zs = (0.545, 0.625);
    wall.cuboid(scene, (-0.16, 0.16), zs, (0.0, 0.008), color);
    let street = [(-0.36, -0.43), (-0.12, -0.44), (0.12, -0.44), (0.36, -0.43)];
    trees(scene, &mut look, &street, (0.28, 0.32));
    trees(
        scene,
        &mut look,
        &[(-0.3, 0.42), (0.02, 0.43), (0.32, 0.42)],
        (0.26, 0.32),
    );
}

/// Rows of windows, with a glass corner above the entrance.
pub fn midrise_office(scene: &mut Scene, style: usize) {
    let mut look = Look::new("midrise-office", style);
    let flip = look.flip();
    scene.lawn(750 + look.form, 0.0);
    scene.paved((-0.6, 0.6), (-0.6, -0.26), PAVER, Some(0.083));
    let glass = Glass.on(GLASS[style]);
    let band = Paint::from(look.color(&[0xf1_eee4, 0xd9_c3a0, 0xc9_d4d6, 0xe6_ddcb, 0xb9_c2c0]));
    let accent = SIGNS[(style * 7 + 1) % 10];
    scene.dye(Dye::Main, band);
    scene.dye(Dye::Second, glass);
    scene.dye(Dye::Third, accent);
    let main = Block {
        xs: mirrored((-0.42, 0.22), flip),
        ys: (-0.2, 0.18),
        z: 0.0,
        floors: 5,
        floor: 0.118,
    };
    main.build(scene, Face::Bands { band, glass });
    main.roof(scene, parapet(band, WHITE));
    let corner = Block {
        xs: mirrored((0.16, 0.42), flip),
        ys: (-0.26, 0.1),
        z: 0.0,
        floors: 6,
        floor: 0.118,
    };
    let face = Face::Glass {
        glass,
        post: Paint::from(0xdf_e3e2),
        step: 0.065,
    };
    corner.build(scene, face);
    corner.roof(scene, parapet(Paint::from(accent), WHITE));
    let (x, top) = (0.29 * flip, corner.top());
    cooler(scene, (x, -0.05), top + 0.004);
    let wall = Wall::Front(corner.ys.0);
    sign(
        scene,
        wall,
        (x - 0.09, x + 0.09),
        (top - 0.06, 0.045),
        accent,
        6,
    );
    wall.door(scene, x - 0.03, 0.0, (0.05, 0.095), 0x2f_3a42, WHITE);
    wall.door(scene, x + 0.03, 0.0, (0.05, 0.095), 0x2f_3a42, WHITE);
    let cover = ((x - 0.12, x + 0.12), (corner.ys.0 - 0.09, corner.ys.0));
    scene.cuboid(cover.0, cover.1, (0.112, 0.122), accent, 0.002);
    for x in [x - 0.105, x + 0.105] {
        let y = corner.ys.0 - 0.08;
        scene.rod(
            Spot(x, y, 0.0),
            Spot(x, y, 0.112),
            0.005,
            Metal.on(0xd6_dadb),
            8,
        );
    }
    roof_machines(scene, (-0.25 * flip, 0.06), main.top() + 0.004, band);
    for at in 0..4 {
        let x = (-0.36 + f64::from(at) * 0.1) * flip;
        let (low, high) = (main.top() + 0.012, main.top() + 0.045);
        let panel = [
            Spot(x - 0.042, -0.14, low),
            Spot(x + 0.042, -0.14, low),
            Spot(x + 0.042, -0.06, high),
            Spot(x - 0.042, -0.06, high),
        ];
        scene.slab(&panel, 0.003, Glass.on(0x24_477a));
    }
    // Parking behind.
    scene.paved((-0.44, 0.44), (0.24, 0.6), 0x5a_5e63, None);
    parking_lines(scene, (-0.42, 0.42), (0.27, 0.44), 6);
    for spot in [0, 1, 3, 5] {
        let spot = (spot + look.form) % 6;
        let car = Car {
            is_tall: spot.is_multiple_of(2),
            color: PAINTS[(spot * 3 + look.form) % 10],
            style: spot,
        };
        let turn = if spot.is_multiple_of(3) {
            PI / 2.0
        } else {
            -PI / 2.0
        };
        car.park(scene, (-0.35 + spot as f64 * 0.14, 0.355), turn, 0.6);
    }
    for side in [-1.0, 1.0] {
        let xs = mirrored((-0.4, -0.12), flip);
        let ys = if side < 0.0 {
            (-0.4, -0.36)
        } else {
            (-0.27, -0.235)
        };
        planter(scene, xs, ys, 0.0, &mut look);
    }
    let places = [
        (-0.43 * flip, -0.44),
        (-0.02 * flip, -0.42),
        (0.45 * flip, -0.42),
        (0.45 * flip, 0.18),
    ];
    trees(scene, &mut look, &places, (0.3, 0.36));
}

/// A hotel with a pool and its name on the roof.
pub fn midrise_hotel(scene: &mut Scene, style: usize) {
    let mut look = Look::new("midrise-hotel", style);
    let flip = look.flip();
    scene.lawn(760 + look.form, 0.0);
    scene.paved((-0.6, 0.6), (-0.6, -0.24), PAVER, Some(0.083));
    let walls = Matte.on(look.color(&[0xf2_d9b0, 0xe9_a98c, 0xf4_efe2, 0xb9_d3cf, 0xec_c8c0]));
    let accent = look.color(&[0xb5_4f3c, 0x2d_7d8a, 0xd9_8a2f, 0x35_6bab, 0x8d_3f63]);
    scene.dye(Dye::Main, walls);
    scene.dye(Dye::Third, accent);
    let face = Face::Windows {
        wall: walls,
        trim: WHITE,
        step: 0.092,
        size: (0.052, 0.066),
    };
    let long = Block {
        xs: (-0.42, 0.42),
        ys: (-0.2, 0.04),
        z: 0.13,
        floors: 5,
        floor: 0.112,
    };
    let wing = Block {
        xs: mirrored((0.18, 0.42), flip),
        ys: (0.04, 0.4),
        floors: 4,
        ..long
    };
    for block in [long, wing] {
        let ground = Block {
            z: 0.0,
            floors: 1,
            floor: 0.13,
            ..block
        };
        let glass = Face::Glass {
            glass: Glass.on(0x79_a9ba),
            post: Paint::from(accent),
            step: 0.08,
        };
        ground.build(scene, glass);
        block.build(scene, face);
        for (wall, along) in block.walls() {
            wall.cuboid(scene, along, (0.124, 0.136), (0.0, 0.012), WHITE);
            let top = block.top();
            wall.cuboid(
                scene,
                along,
                (top - 0.004, top + 0.014),
                (0.0, 0.014),
                accent,
            );
        }
        block.roof(scene, parapet(walls, accent));
    }
    let rail = Paint::from(accent);
    for floor in 0..5 {
        let z = 0.13 + f64::from(floor) * 0.112 + 0.012;
        for bay in [0, 2, 6, 8] {
            let (from, to) = Block::bay(long.xs, 9, bay);
            balcony(
                scene,
                Wall::Front(long.ys.0),
                (from + 0.008, to - 0.008),
                z,
                0.04,
                rail,
            );
        }
    }
    let top = long.top();
    // Letters on a frame.
    for x in [-0.16, 0.0, 0.16] {
        scene.rod(
            Spot(x, -0.13, top),
            Spot(x, -0.13, top + 0.1),
            0.004,
            0x56_5c60u32,
            6,
        );
    }
    for letter in 0..5 {
        let x = -0.17 + f64::from(letter) * 0.075;
        let xs = (x, x + 0.045);
        scene.cuboid(
            xs,
            (-0.14, -0.128),
            (top + 0.045, top + 0.115),
            Glow.on(accent),
            0.003,
        );
    }
    roof_machines(scene, (0.26 * flip, -0.06), top + 0.004, walls);
    cooler(scene, (0.3 * flip, 0.24), wing.top() + 0.004);
    // The driveway below a wide roof.
    scene.paved((-0.2, 0.2), (-0.6, -0.2), 0x6a_6e72, None);
    let wall = Wall::Front(long.ys.0);
    for u in [-0.035, 0.035] {
        wall.door(scene, u, 0.0, (0.055, 0.1), 0x2f_3a42, 0xe6_c766);
    }
    scene.cuboid((-0.17, 0.17), (-0.37, -0.2), (0.118, 0.134), accent, 0.003);
    for (x, y) in [(-0.15, -0.35), (0.15, -0.35)] {
        scene.rod(Spot(x, y, 0.0), Spot(x, y, 0.118), 0.008, WHITE, 10);
    }
    let car = Car {
        is_tall: true,
        color: 0x25_2a30,
        style: 0,
    };
    car.park(scene, (0.02, -0.29), 0.0, 0.66);
    pool(scene, (-0.14 * flip, 0.24), (0.36, 0.17));
    for x in [-0.36, 0.08] {
        garden_table(scene, (x * flip, 0.3), accent);
    }
    for side in [-1.0, 1.0] {
        planter(
            scene,
            mirrored((0.24, 0.42), side),
            (-0.31, -0.265),
            0.0,
            &mut look,
        );
    }
    let places = [
        (-0.4, -0.42),
        (0.4, -0.42),
        (-0.41 * flip, 0.14),
        (-0.4 * flip, 0.42),
        (0.02 * flip, 0.42),
    ];
    trees(scene, &mut look, &places, (0.28, 0.36));
}

/// Glass that steps back twice on the way up.
pub fn glass_tower(scene: &mut Scene, style: usize) {
    let mut look = Look::new("glass-tower", style);
    let flip = look.flip();
    plaza(scene);
    let glass = Glass.on(GLASS[style]);
    let post = Paint::from(look.color(&[0xe8_ebe9, 0xc9_a56a, 0x3c_4c58, 0xd9_dedd, 0x7c_5f48]));
    let accent = SIGNS[(style * 3 + 5) % 10];
    scene.dye(Dye::Main, glass);
    scene.dye(Dye::Second, post);
    scene.dye(Dye::Third, accent);
    let face = Face::Glass {
        glass,
        post,
        step: 0.06,
    };
    let tiers = [
        ((-0.36, 0.36), (-0.27, 0.33), 4),
        ((-0.29, 0.29), (-0.2, 0.27), 6),
        (
            mirrored((-0.2, 0.2), flip),
            (-0.12, 0.2),
            if look.form == 0 { 5 } else { 3 },
        ),
    ];
    let mut z = 0.0;
    for (xs, ys, floors) in tiers {
        let tier = Block {
            xs,
            ys,
            z,
            floors,
            floor: 0.108,
        };
        tier.build(scene, face);
        tier.roof(scene, parapet(post, WHITE));
        for (wall, (from, to)) in tier.walls() {
            for u in [from, to] {
                let across = (u - 0.012, u + 0.012);
                wall.cuboid(scene, across, (z, tier.top() + 0.026), (0.0, 0.012), post);
            }
        }
        z = tier.top();
        // Plants on what is left of the roof.
        if floors != tiers[2].2 || ys.0 < -0.15 {
            let ys = (ys.0 + 0.02, ys.0 + 0.055);
            planter(scene, (xs.0 + 0.04, xs.1 - 0.04), ys, z + 0.004, &mut look);
        }
    }
    let crown = ((-0.1, 0.1), (-0.04, 0.12));
    scene.cuboid(crown.0, crown.1, (z, z + 0.075), post, 0.003);
    sign(
        scene,
        Wall::Front(-0.04),
        (-0.09, 0.09),
        (z + 0.018, 0.042),
        accent,
        4,
    );
    let at = |up: f64| Spot(0.04 * flip, 0.06, z + up);
    scene.cone(at(0.075), at(0.24), (0.007, 0.002), 0xe6_e8e6u32, 8);
    // The entrance.
    let wall = Wall::Front(-0.27);
    wall.cuboid(scene, (-0.1, 0.1), (0.0, 0.17), (0.0, 0.03), post);
    for u in [-0.04, 0.04] {
        Wall::Front(-0.3).door(scene, u, 0.0, (0.06, 0.12), 0x2f_3a42, accent);
    }
    scene.cuboid((-0.13, 0.13), (-0.37, -0.27), (0.17, 0.182), accent, 0.003);
    fountain(scene, (-0.27 * flip, -0.4), 0.07);
    planter(
        scene,
        mirrored((0.17, 0.4), flip),
        (-0.4, -0.355),
        0.0,
        &mut look,
    );
    let places = [
        (0.43, -0.45),
        (-0.43, -0.43),
        (0.43, 0.1),
        (-0.43, 0.14),
        (0.2, 0.43),
        (-0.2, 0.43),
    ];
    trees(scene, &mut look, &places, (0.3, 0.36));
}

/// A high hotel on a base with a pool on its roof.
pub fn grand_hotel(scene: &mut Scene, style: usize) {
    let mut look = Look::new("grand-hotel", style);
    let flip = look.flip();
    plaza(scene);
    let walls = Matte.on(look.color(&[0xf0_e3ca, 0xd8_b48f, 0xf5_f1e8, 0xc9_d5da, 0xe5_bfa9]));
    let accent = look.color(&[0xc4_9a4a, 0x7c_3b46, 0x2d_7d8a, 0x34_4f7a, 0x5a_7f5a]);
    scene.dye(Dye::Main, walls);
    scene.dye(Dye::Third, accent);
    let base = Block {
        xs: (-0.42, 0.42),
        ys: (-0.27, 0.36),
        z: 0.0,
        floors: 2,
        floor: 0.135,
    };
    let glass = Face::Glass {
        glass: Glass.on(0x79_a9ba),
        post: walls,
        step: 0.12,
    };
    base.build(scene, glass);
    for (wall, along) in base.walls() {
        wall.cuboid(scene, along, (0.126, 0.144), (0.0, 0.014), walls);
        wall.cuboid(scene, along, (0.255, 0.285), (0.0, 0.016), accent);
    }
    let deck = base.top();
    base.roof(scene, parapet(walls, accent));
    let tower = Block {
        xs: (-0.38, 0.38),
        ys: (0.08, 0.32),
        z: deck,
        floors: if look.form == 0 { 12 } else { 10 },
        floor: 0.098,
    };
    let face = Face::Windows {
        wall: walls,
        trim: shade(walls.color, 0.88),
        step: 0.076,
        size: (0.05, 0.064),
    };
    tower.build(scene, face);
    let top = tower.top();
    for (wall, along) in tower.walls() {
        for floor in (3..tower.floors).step_by(3) {
            let z = deck + floor as f64 * tower.floor;
            wall.cuboid(scene, along, (z - 0.005, z + 0.006), (0.0, 0.01), accent);
        }
        for u in [along.0, along.1] {
            let zs = (deck, top + 0.05);
            wall.cuboid(scene, (u - 0.016, u + 0.016), zs, (0.0, 0.016), walls);
        }
        wall.cuboid(scene, along, (top - 0.006, top + 0.03), (0.0, 0.02), accent);
    }
    tower.roof(scene, parapet(walls, accent));
    let core = ((-0.07, 0.07), (0.05, 0.1));
    scene.cuboid(core.0, core.1, (deck, top + 0.09), accent, 0.003);
    let front = Wall::Front(0.05);
    front.cuboid(
        scene,
        (-0.05, 0.05),
        (deck + 0.02, top),
        (0.0, 0.004),
        Glass.on(0x5d_94b3),
    );
    for letter in 0..4 {
        let z = top - 0.02 - f64::from(letter) * 0.075;
        front.cuboid(
            scene,
            (-0.026, 0.026),
            (z, z + 0.055),
            (0.0, 0.014),
            Glow.on(0xff_e9b0),
        );
    }
    roof_machines(scene, (0.24 * flip, 0.2), top + 0.004, walls);
    // The pool above the entrance.
    let first = scene.parts.len();
    pool(scene, (-0.18 * flip, -0.1), (0.28, 0.13));
    for x in [0.1, 0.22, 0.34] {
        garden_table(scene, (x * flip, -0.12), accent);
    }
    for part in &mut scene.parts[first..] {
        part.is_flat = false;
        for corner in &mut part.corners {
            corner.2 += deck + 0.006;
        }
    }
    let wall = Wall::Front(base.ys.0);
    for u in [-0.045, 0.045] {
        wall.door(scene, u, 0.0, (0.07, 0.11), 0x4a_3a2c, 0xe6_c766);
    }
    scene.cuboid((-0.16, 0.16), (-0.4, -0.27), (0.13, 0.15), accent, 0.003);
    for x in [-0.14, 0.14] {
        scene.rod(
            Spot(x, -0.385, 0.0),
            Spot(x, -0.385, 0.13),
            0.008,
            Metal.on(0xe6_c766),
            10,
        );
    }
    scene.paved((-0.045, 0.045), (-0.6, -0.27), 0xa8_3a3a, None);
    let car = Car {
        is_tall: false,
        color: 0xf0_c04c,
        style: 1,
    };
    car.park(scene, (0.27 * flip, -0.4), 0.0, 0.7);
    let places = [
        (-0.42, -0.42),
        (-0.27 * flip, -0.42),
        (0.44, -0.38),
        (-0.3, 0.44),
        (0.0, 0.44),
        (0.3, 0.44),
    ];
    trees(scene, &mut look, &places, (0.26, 0.32));
}

/// The seat of a company: a glass tower in a frame of steel.
pub fn headquarters(scene: &mut Scene, style: usize) {
    const FLOOR: f64 = 0.108;
    let mut look = Look::new("headquarters", style);
    let flip = look.flip();
    plaza(scene);
    let glass = Glass.on(look.color(&[0x3f_7fa0, 0x5a_9c94, 0x6d_86ad, 0x8a_a3a0, 0x46_6f8f]));
    let steel = Satin.on(look.color(&[0xf1_f2ee, 0x3a_454d, 0xe3_dccb, 0x50_403a, 0xdb_e2e4]));
    let accent = SIGNS[(style * 3 + 2) % 10];
    scene.dye(Dye::Main, glass);
    scene.dye(Dye::Second, steel);
    scene.dye(Dye::Third, accent);
    let tower = Block {
        xs: (-0.24, 0.24),
        ys: (-0.14, 0.3),
        z: 0.13,
        floors: if look.form == 0 { 14 } else { 12 },
        floor: FLOOR,
    };
    let face = Face::Glass {
        glass,
        post: steel,
        step: 0.08,
    };
    let hall = Block {
        xs: (-0.19, 0.19),
        ys: (-0.09, 0.25),
        z: 0.0,
        floors: 1,
        floor: 0.13,
    };
    hall.build(scene, face);
    tower.build(scene, face);
    let top = tower.top();
    for (x, y) in [(-0.24, -0.14), (0.24, -0.14), (0.24, 0.3), (-0.24, 0.3)] {
        let post = ((x - 0.016, x + 0.016), (y - 0.016, y + 0.016));
        scene.cuboid(post.0, post.1, (0.0, top + 0.06), steel, 0.003);
    }
    // Braces zigzag up each side.
    let steps = tower.floors / 4;
    for (wall, (from, to)) in tower.walls() {
        let at = |u: f64, z: f64| match wall {
            Wall::Front(y) => Spot(u, y - 0.012, z),
            Wall::Back(y) => Spot(-u, y + 0.012, z),
            Wall::Right(x) => Spot(x + 0.012, u, z),
            Wall::Left(x) => Spot(x - 0.012, -u, z),
        };
        let rise = (top - 0.13) / steps as f64;
        for step in 0..steps {
            let (low, high) = (0.13 + step as f64 * rise, 0.13 + (step + 1) as f64 * rise);
            let (a, b) = if step % 2 == 0 {
                (from, to)
            } else {
                (to, from)
            };
            scene.rod(at(a, low), at(b, high), 0.008, steel, 8);
            wall.cuboid(
                scene,
                (from, to),
                (high - 0.007, high + 0.007),
                (0.0, 0.014),
                steel,
            );
        }
        wall.cuboid(
            scene,
            (from, to),
            (top + 0.045, top + 0.06),
            (-0.01, 0.014),
            steel,
        );
        wall.cuboid(scene, (from, to), (0.122, 0.138), (0.0, 0.014), steel);
    }
    scene.cuboid(tower.xs, tower.ys, (top, top + 0.006), DECK, 0.0);
    let hut = ((-0.13, 0.13), (-0.02, 0.18));
    scene.cuboid(hut.0, hut.1, (top, top + 0.1), glass, 0.003);
    sign(
        scene,
        Wall::Front(-0.02),
        (-0.1, 0.1),
        (top + 0.065, 0.06),
        accent,
        3,
    );
    for (x, high) in [(-0.05, 0.26), (0.04, 0.2)] {
        let at = |up: f64| Spot(x * flip, 0.1, top + up);
        scene.cone(at(0.1), at(high), (0.006, 0.002), 0xe6_e8e6u32, 8);
    }
    for u in [-0.04, 0.04] {
        Wall::Front(-0.09).door(scene, u, 0.0, (0.065, 0.11), 0x2f_3a42, accent);
    }
    // A long pool on the plaza, and a sculpture.
    let water = (mirrored((-0.42, -0.1), flip), (-0.36, -0.26));
    scene.cuboid(water.0, water.1, (0.0, 0.012), 0xb9_b1a3u32, 0.002);
    let inner = ((water.0.0 + 0.012, water.0.1 - 0.012), (-0.348, -0.272));
    scene.cuboid(inner.0, inner.1, (0.012, 0.014), Water.on(0x4f_b7d2), 0.0);
    let x = 0.26 * flip;
    scene.cuboid(
        (x - 0.035, x + 0.035),
        (-0.345, -0.275),
        (0.0, 0.02),
        0xa9_a294u32,
        0.002,
    );
    for turn in 0..8 {
        let angle = |turn: i32| f64::from(turn) * PI / 4.0;
        let at = |turn: i32| {
            let (sine, cosine) = angle(turn).sin_cos();
            Spot(x + cosine * 0.045, -0.31, 0.068 + sine * 0.045)
        };
        scene.rod(at(turn), at(turn + 1), 0.009, Satin.on(accent), 10);
    }
    planter(
        scene,
        mirrored((0.33, 0.4), flip),
        (-0.2, 0.2),
        0.0,
        &mut look,
    );
    planter(
        scene,
        mirrored((-0.4, -0.33), flip),
        (-0.2, 0.2),
        0.0,
        &mut look,
    );
    let places = [
        (-0.42, -0.44),
        (0.42, -0.44),
        (0.4, 0.4),
        (-0.4, 0.4),
        (0.0, 0.43),
    ];
    trees(scene, &mut look, &places, (0.3, 0.38));
}
