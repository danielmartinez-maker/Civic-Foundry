//! People, who head east. What they wear is dyed on the map.

use std::f64::consts::TAU;

use prism_game::scene::extras::{CYCLISTS, STRIDE, WALKERS};

use crate::color::Finish::{Metal, Satin};
use crate::color::{Paint, Rgb};
use crate::scene::{MAIN, SECOND, Scene, Spot, THIRD, WHITE};

const SKINS: [Rgb; 4] = [0xf2_c6a0, 0xc9_8d62, 0x8d_5a3b, 0xe8_b48a];
const SHOE: Rgb = 0x2f_2a2a;
const HIP: f64 = 0.105;
const SHOULDER: f64 = 0.178;
const LEG: f64 = 0.052;
const ARM: f64 = 0.042;

/// How someone stands, with all angles forward from straight down.
struct Figure {
    skin: Rgb,
    top: Paint,
    trousers: Paint,
    /// Of all of them.
    size: f64,
    /// How far they lean forward.
    lean: f64,
    /// Up and down with each step.
    lift: f64,
    /// Thigh and shin of the legs on the right and the left.
    legs: [(f64, f64); 2],
    /// The upper and the lower arm.
    arms: [(f64, f64); 2],
    has_skirt: bool,
    has_sleeves: bool,
}

fn swung(from: Spot, angle: f64, length: f64) -> Spot {
    from + Spot(angle.sin() * length, 0.0, -angle.cos() * length)
}

impl Figure {
    /// Walking, with a longer step for those who run.
    fn walking(kind: usize, pose: usize, stride: f64) -> Self {
        let phase = pose as f64 / STRIDE as f64 * TAU;
        let leg = |phase: f64| {
            let thigh = phase.sin() * stride;
            // The knee bends while the foot is in the air.
            let bend = (phase.cos()).max(0.0) * stride * 1.5 + 0.08;
            (thigh + 0.05, thigh - bend)
        };
        let arm = |phase: f64| {
            let upper = phase.sin() * stride * 0.9;
            (upper, upper + 0.25 + stride * 0.4)
        };
        Self {
            skin: SKINS[kind % SKINS.len()],
            top: MAIN.into(),
            trousers: SECOND.into(),
            size: 1.0,
            lean: 0.03,
            lift: (phase * 2.0).cos() * -0.004 * (stride / 0.5),
            legs: [leg(phase), leg(phase + TAU / 2.0)],
            arms: [arm(phase + TAU / 2.0), arm(phase)],
            has_skirt: false,
            has_sleeves: true,
        }
    }

    /// Returns where the hands and the head are.
    fn build(&self, scene: &mut Scene) -> ([Spot; 2], Spot) {
        let up = |x: f64, y: f64, z: f64| Spot(x, y, z + self.lift);
        let hip = up(0.0, 0.0, HIP);
        let chest = up(self.lean.sin() * 0.08, 0.0, SHOULDER);
        for (side, (thigh, shin)) in [-1.0, 1.0].into_iter().zip(self.legs) {
            let from = hip + Spot(0.0, side * 0.0165, 0.0);
            let knee = swung(from, thigh, LEG);
            let foot = swung(knee, shin, LEG);
            let (leg, below) = if self.has_skirt {
                (Paint::from(self.skin), self.skin.into())
            } else {
                (self.trousers, self.trousers)
            };
            scene.cone(from, knee, (0.0165, 0.0135), leg, 8);
            scene.cone(knee, foot, (0.0135, 0.011), below, 8);
            let toe = foot + Spot(0.012, 0.0, -0.001);
            scene.ball(toe - Spot(0.004, 0.0, 0.0), 0.0165, 0.009, SHOE);
        }
        if self.has_skirt {
            let hem = hip - Spot(0.0, 0.0, 0.05);
            scene.cone(
                hem,
                hip + Spot(0.0, 0.0, 0.02),
                (0.042, 0.022),
                self.trousers,
                12,
            );
        } else {
            scene.ball(hip + Spot(0.0, 0.0, 0.004), 0.031, 0.02, self.trousers);
        }
        scene.cone(hip, chest, (0.028, 0.034), self.top, 12);
        scene.ball(chest, 0.034, 0.016, self.top);
        let mut hands = [chest; 2];
        for (at, (upper, lower)) in self.arms.into_iter().enumerate() {
            let side = if at == 0 { -1.0 } else { 1.0 };
            let from = chest + Spot(0.0, side * 0.038, -0.001);
            let elbow = swung(from, upper, ARM) + Spot(0.0, side * 0.006, 0.0);
            let hand = swung(elbow, lower, ARM * 0.9);
            let sleeve = if self.has_sleeves {
                self.top
            } else {
                self.skin.into()
            };
            scene.ball(from, 0.0145, 0.0145, self.top);
            scene.cone(from, elbow, (0.0125, 0.0105), self.top, 8);
            scene.cone(elbow, hand, (0.0105, 0.009), sleeve, 8);
            scene.ball(hand, 0.0115, 0.0115, self.skin);
            hands[at] = hand;
        }
        let head = chest + Spot(self.lean.sin() * 0.04 + 0.002, 0.0, 0.047);
        scene.rod(chest, head, 0.012, self.skin, 8);
        scene.ball(head, 0.03, 0.033, self.skin);
        (hands, head)
    }
}

fn hair(scene: &mut Scene, head: Spot, is_long: bool) {
    scene.ball(head + Spot(-0.006, 0.0, 0.009), 0.032, 0.028, THIRD);
    if is_long {
        scene.ball(head + Spot(-0.02, 0.0, -0.014), 0.023, 0.034, THIRD);
    }
}

fn hat(scene: &mut Scene, head: Spot, paint: impl Into<Paint> + Copy, brim: f64) {
    let at = |z: f64| head + Spot(0.0, 0.0, z);
    scene.rod(at(0.013), at(0.017), 0.031 + brim, paint, 16);
    scene.cone(at(0.016), at(0.04), (0.031, 0.024), paint, 16);
}

fn helmet(scene: &mut Scene, head: Spot, paint: impl Into<Paint> + Copy) {
    scene.ball(head + Spot(0.0, 0.0, 0.012), 0.036, 0.029, paint);
}

/// A bag at the end of an arm.
fn bag(scene: &mut Scene, hand: Spot, (long, high): (f64, f64), paint: impl Into<Paint>) {
    let Spot(x, y, z) = hand;
    let zs = (z - 0.008 - high, z - 0.008);
    scene.cuboid(
        (x - long, x + long),
        (y - 0.008, y + 0.008),
        zs,
        paint,
        0.003,
    );
}

fn dog(scene: &mut Scene, at: Spot, pose: usize) {
    let coat: Rgb = 0xa8_7446;
    let Spot(x, y, _) = at;
    let body = |x1: f64, z: f64| Spot(x + x1, y, z);
    scene.rod(body(-0.028, 0.04), body(0.022, 0.042), 0.015, coat, 10);
    scene.ball(body(0.034, 0.058), 0.0165, 0.0155, coat);
    scene.rod(body(0.036, 0.054), body(0.056, 0.051), 0.007, coat, 8);
    for side in [-1.0, 1.0] {
        let ear = body(0.028, 0.07) + Spot(0.0, side * 0.011, 0.0);
        scene.ball(ear, 0.006, 0.011, 0x6e_4526u32);
    }
    let wag = (pose as f64 / STRIDE as f64 * TAU * 2.0).sin() * 0.014;
    scene.rod(
        body(-0.028, 0.045),
        body(-0.047, 0.066) + Spot(0.0, wag, 0.0),
        0.004,
        coat,
        6,
    );
    for (leg, (dx, dy)) in [
        (-0.022, -0.01),
        (-0.022, 0.01),
        (0.017, -0.01),
        (0.017, 0.01),
    ]
    .into_iter()
    .enumerate()
    {
        let turn = if leg == 0 || leg == 3 { 0.0 } else { 0.5 };
        let swing = ((pose as f64 / STRIDE as f64 + turn) * TAU).sin() * 0.45;
        let from = body(dx, 0.036) + Spot(0.0, dy, 0.0);
        scene.rod(from, swung(from, swing, 0.034), 0.0055, coat, 6);
    }
}

fn stroller(scene: &mut Scene, at: f64) {
    let cloth = Satin.on(THIRD);
    scene.cuboid(
        (at - 0.032, at + 0.036),
        (-0.022, 0.022),
        (0.052, 0.082),
        cloth,
        0.008,
    );
    scene.ball(Spot(at - 0.014, 0.0, 0.088), 0.027, 0.026, cloth);
    scene.ball(Spot(at + 0.012, 0.0, 0.092), 0.013, 0.013, SKINS[0]);
    let grip = Spot(at - 0.066, 0.0, 0.125);
    for side in [-1.0, 1.0] {
        let y = Spot(0.0, side * 0.02, 0.0);
        scene.rod(
            Spot(at + 0.02, 0.0, 0.05) + y,
            grip + y,
            0.003,
            0x55_5d62u32,
            6,
        );
        for x in [at - 0.028, at + 0.032] {
            let wheel = |out: f64| Spot(x, side * out, 0.015);
            scene.rod(wheel(0.022), wheel(0.028), 0.015, 0x33_383cu32, 12);
        }
    }
}

pub fn walker(scene: &mut Scene, kind: usize, pose: usize) {
    debug_assert!(kind < WALKERS);
    let first = scene.parts.len();
    let stride = [0.48, 0.44, 0.52, 0.28, 0.78, 0.5, 0.44, 0.4, 0.42][kind];
    let mut figure = Figure::walking(kind, pose, stride);
    match kind {
        1 => figure.has_skirt = true,
        2 => figure.size = 0.76,
        3 => figure.lean = 0.35,
        4 => {
            figure.lean = 0.3;
            figure.has_sleeves = false;
            for arm in &mut figure.arms {
                arm.1 = arm.0 + 1.4;
            }
        }
        5 => figure.has_skirt = false,
        // One hand holds the lead, both push, or both carry.
        6 => figure.arms[0] = (0.5, 0.9),
        7 => figure.arms = [(0.65, 1.15); 2],
        8 => {
            figure.has_skirt = true;
            for arm in &mut figure.arms {
                *arm = (arm.0 * 0.25, arm.0 * 0.25 + 0.05);
            }
        }
        _ => {}
    }
    let (hands, head) = figure.build(scene);
    match kind {
        0 => hair(scene, head, false),
        1 => hair(scene, head, true),
        2 => {
            hat(scene, head, MAIN, 0.0);
            scene.cuboid(
                (-0.056, -0.028),
                (-0.024, 0.024),
                (0.118, 0.176),
                THIRD,
                0.007,
            );
        }
        3 => {
            hat(scene, head, THIRD, 0.014);
            let hand = hands[0];
            let foot = Spot(hand.0 + 0.012, hand.1, 0.0);
            scene.rod(hand + Spot(0.0, 0.0, 0.006), foot, 0.0035, 0x6b_4a35u32, 6);
        }
        4 => {
            hair(scene, head, false);
            let band = |z: f64| head + Spot(0.0, 0.0, z);
            scene.rod(band(0.008), band(0.015), 0.0335, WHITE, 14);
        }
        5 => {
            hair(scene, head, false);
            bag(scene, hands[0], (0.024, 0.032), 0x5a_3c28u32);
            scene.cuboid((0.03, 0.037), (-0.005, 0.005), (0.13, 0.178), THIRD, 0.0);
        }
        6 => {
            hair(scene, head, false);
            let at = Spot(0.11, -0.035, 0.0);
            dog(scene, at, pose);
            scene.rod(
                hands[0],
                at + Spot(0.02, 0.0, 0.052),
                0.0018,
                0xc8_412fu32,
                5,
            );
        }
        7 => {
            hair(scene, head, true);
            stroller(scene, 0.125);
        }
        _ => {
            hair(scene, head, true);
            bag(scene, hands[0], (0.018, 0.034), 0xe0_634au32);
            bag(scene, hands[1], (0.016, 0.03), 0xf0_c04cu32);
        }
    }
    scene.place(first, Spot(0.0, 0.0, 0.0), 0.0, figure.size);
}

pub fn cyclist(scene: &mut Scene, kind: usize, pose: usize) {
    debug_assert!(kind < CYCLISTS);
    const WHEEL: f64 = 0.042;
    let frame: Paint = Satin.on(THIRD);
    let phase = pose as f64 / STRIDE as f64 * TAU;
    let is_cargo = kind == 3;
    let front = if is_cargo { 0.135 } else { 0.074 };
    let (back, crank) = (Spot(-0.066, 0.0, WHEEL), Spot(-0.004, 0.0, 0.043));
    let (saddle, head) = (Spot(-0.026, 0.0, 0.106), Spot(0.05, 0.0, 0.112));
    let ahead = Spot(front, 0.0, WHEEL);
    for hub in [back, ahead] {
        let radius = if is_cargo && hub == ahead {
            0.03
        } else {
            WHEEL
        };
        let hub = Spot(hub.0, 0.0, radius);
        scene.ring(hub, radius - 0.004, 0.0045, 0x2a_2e31u32);
        for spoke in 0..3 {
            let turn = -phase + f64::from(spoke) * TAU / 6.0;
            let out = Spot(turn.cos() * 0.8, 0.0, turn.sin() * 0.8) * radius;
            scene.rod(hub - out, hub + out, 0.0013, Metal.on(0xcc_d1d3), 4);
        }
    }
    for (from, to) in [
        (back, crank),
        (crank, saddle),
        (saddle, back),
        (crank, head),
        (saddle, head),
    ] {
        scene.rod(from, to, 0.0042, frame, 6);
    }
    scene.rod(
        head,
        Spot(front, 0.0, if is_cargo { 0.03 } else { WHEEL }),
        0.0042,
        frame,
        6,
    );
    scene.cuboid(
        (-0.045, -0.01),
        (-0.011, 0.011),
        (0.106, 0.114),
        0x2a_2422u32,
        0.003,
    );
    let lean: f64 = [0.62, 0.22, 0.4, 0.25][kind];
    let grip = Spot(0.052, 0.0, if kind == 0 { 0.118 } else { 0.134 });
    scene.rod(head, grip, 0.0035, 0x3a_3f44u32, 6);
    let bar = |y: f64| grip + Spot(0.0, y, 0.0);
    scene.rod(bar(-0.034), bar(0.034), 0.0035, 0x3a_3f44u32, 6);
    let hip = saddle + Spot(0.0, 0.0, 0.018);
    let chest = hip + Spot(lean.sin(), 0.0, lean.cos()) * 0.076;
    for (side, turn) in [(-1.0, 0.0), (1.0, TAU / 2.0)] {
        let angle = -phase + turn;
        let pedal = crank + Spot(angle.cos() * 0.021, side * 0.018, angle.sin() * 0.021);
        scene.rod(
            crank + Spot(0.0, side * 0.012, 0.0),
            pedal,
            0.003,
            0x55_5d62u32,
            5,
        );
        let from = hip + Spot(0.0, side * 0.0165, 0.0);
        // Both parts of a leg are as long, so the knee is above the middle.
        let way = pedal - from;
        let reach = way.length();
        let bend = (0.056_f64.powi(2) - (reach / 2.0).powi(2)).max(0.0).sqrt();
        let out = Spot(-way.2, 0.0, way.0).unit();
        let knee = from + way * 0.5 + out * bend * if out.0 < 0.0 { -1.0 } else { 1.0 };
        scene.cone(from, knee, (0.0165, 0.0135), SECOND, 8);
        scene.cone(knee, pedal, (0.0135, 0.011), SECOND, 8);
        scene.ball(pedal + Spot(0.006, 0.0, -0.002), 0.0165, 0.009, SHOE);
        let shoulder = chest + Spot(0.0, side * 0.034, -0.002);
        let hand = bar(side * 0.032);
        let elbow = shoulder.toward(hand, 0.5) - Spot(0.004, 0.0, 0.011);
        scene.cone(shoulder, elbow, (0.0125, 0.0105), MAIN, 8);
        scene.cone(elbow, hand, (0.0105, 0.009), MAIN, 8);
        scene.ball(hand, 0.011, 0.011, SKINS[kind]);
    }
    scene.ball(hip, 0.029, 0.02, SECOND);
    scene.cone(hip, chest, (0.028, 0.033), MAIN, 12);
    scene.ball(chest, 0.033, 0.016, MAIN);
    let top = chest + Spot(lean.sin() * 0.03 + 0.004, 0.0, 0.044);
    scene.rod(chest, top, 0.011, SKINS[kind], 8);
    scene.ball(top, 0.029, 0.032, SKINS[kind]);
    match kind {
        0 | 2 => helmet(scene, top, Satin.on(if kind == 0 { WHITE } else { THIRD })),
        1 => {
            hair(scene, top, true);
            let basket = ((0.066, 0.104), (-0.022, 0.022), (0.092, 0.122));
            scene.cuboid(basket.0, basket.1, basket.2, 0xb8_8a58u32, 0.003);
            scene.ball(Spot(0.085, 0.0, 0.125), 0.017, 0.013, 0x7f_a84bu32);
        }
        _ => {
            hair(scene, top, false);
            scene.cuboid((0.062, 0.128), (-0.03, 0.03), (0.034, 0.086), THIRD, 0.005);
            scene.ball(Spot(0.095, 0.0, 0.1), 0.02, 0.021, SKINS[1]);
        }
    }
    if kind == 2 {
        let xs = (chest.0 - 0.066, chest.0 - 0.02);
        let zs = (chest.2 - 0.05, chest.2 + 0.008);
        scene.cuboid(xs, (-0.03, 0.03), zs, THIRD, 0.006);
    }
}

/// Someone who builds, in a vest and with a helmet.
pub fn worker(scene: &mut Scene, does: Work, pose: usize) {
    const VEST: Paint = Satin.on(0xff_8a1e);
    let phase = pose as f64 / STRIDE as f64 * TAU;
    let stride = if does == Work::Carrying { 0.44 } else { 0.0 };
    let mut figure = Figure::walking(does as usize + 1, pose, stride);
    figure.trousers = 0x3a_5478.into();
    figure.top = VEST;
    match does {
        Work::Carrying => figure.arms = [(2.3, 2.9), (0.1, 0.4)],
        Work::Hammering => {
            // Up slowly, and down at once.
            let share = pose as f64 / STRIDE as f64;
            let up = if share < 0.7 {
                share / 0.7
            } else {
                (1.0 - share) / 0.3
            };
            figure.arms = [(0.7 + 1.7 * up, 1.3 + 1.9 * up), (0.6, 1.3)];
            figure.legs = [(0.3, 0.0), (-0.25, -0.3)];
            figure.lean = 0.35 - 0.2 * up;
        }
        Work::Drilling => {
            // The drill shakes from picture to picture, and whoever holds it sways slowly.
            let shake = if pose.is_multiple_of(2) { 1.0 } else { -1.0 };
            let elbow = 1.1 + shake * 0.07;
            figure.arms = [(0.75, elbow), (0.75, elbow)];
            figure.legs = [(0.25, 0.1), (-0.25, -0.1)];
            figure.lift = shake * 0.004;
            figure.lean = 0.2 + (phase + 0.4).sin() * 0.07;
        }
    }
    let (hands, head) = figure.build(scene);
    let chest = Spot(0.004, 0.0, 0.145 + figure.lift);
    let band = |z: f64| chest + Spot(0.0, 0.0, z);
    scene.rod(band(0.0), band(0.007), 0.034, 0xf4_f2dau32, 14);
    helmet(scene, head, Satin.on(THIRD));
    let brim = |z: f64| head + Spot(0.006, 0.0, z);
    scene.rod(brim(0.01), brim(0.014), 0.039, Satin.on(THIRD), 16);
    match does {
        Work::Carrying => {
            let Spot(_, y, z) = hands[0];
            let zs = (z + 0.004, z + 0.012);
            scene.cuboid((-0.12, 0.14), (y - 0.012, y + 0.012), zs, 0xd0_a56cu32, 0.0);
        }
        Work::Hammering => {
            let hand = hands[0];
            let way = swung(Spot(0.0, 0.0, 0.0), figure.arms[0].1 + 0.9, 1.0);
            let end = hand + way * 0.05;
            scene.rod(hand - way * 0.012, end, 0.0035, 0xb0_7f49u32, 6);
            let across = Spot(way.2, 0.0, -way.0) * 0.016;
            scene.rod(end - across, end + across, 0.0085, Metal.on(0x6a_7074), 8);
        }
        Work::Drilling => {
            let Spot(x, _, z) = hands[0];
            let bar = |y: f64| Spot(x, y, z);
            scene.rod(bar(-0.046), bar(0.046), 0.004, 0x33_383cu32, 6);
            let (low, high) = (Spot(x, 0.0, 0.03), Spot(x, 0.0, z + 0.006));
            scene.rod(low, high, 0.012, Satin.on(0xf0_b12c), 10);
            scene.rod(Spot(x, 0.0, 0.0), low, 0.005, 0x6a_7074u32, 6);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Carrying,
    Hammering,
    Drilling,
}
