//! Trees, shrubs and hedges.

use std::f64::consts::TAU;

use crate::chance::Chance;
use crate::color::Rgb;
use crate::scene::{Scene, Span, Spot, Tuft};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tree {
    Oak,
    Maple,
    Birch,
    Autumn,
    Red,
    Blossom,
    Pine,
}

use Tree::{Autumn, Birch, Blossom, Maple, Oak, Pine, Red};

const BARK: Rgb = 0x7a_5f48;

impl Tree {
    pub fn leaves(self) -> [Rgb; 4] {
        match self {
            Oak => [0x5f_8a35, 0x6d_983c, 0x54_802f, 0x7b_a545],
            Maple => [0x74_a13a, 0x83_b044, 0x67_9434, 0x91_bb50],
            Birch => [0x8f_b24a, 0xa0_c058, 0x83_a842, 0xae_ca66],
            Autumn => [0xd9_9a35, 0xe2_ab42, 0xcf_8430, 0xe8_b954],
            Red => [0xc0_583a, 0xcf_6b41, 0xb0_4a35, 0xd9_7e4b],
            Blossom => [0xea_b7c4, 0xf2_ccd5, 0xe3_a4b6, 0xf7_dfe4],
            Pine => [0x4d_8048, 0x5a_8f50, 0x44_7542, 0x68_9c58],
        }
    }
}

pub fn tree(scene: &mut Scene, at: (f64, f64), height: f64, kind: Tree, chance: &mut Chance) {
    slim_tree(scene, at, height, kind, 1.0, chance);
}

/// `slim` is how wide it is next to others of that height.
pub fn slim_tree(
    scene: &mut Scene,
    (x, y): (f64, f64),
    height: f64,
    kind: Tree,
    slim: f64,
    chance: &mut Chance,
) {
    let foot = Spot(x, y, 0.0);
    let mut tufts = Vec::new();
    if kind == Pine {
        const TIERS: usize = 6;
        scene.rod(
            foot,
            foot + Spot(0.0, 0.0, height * 0.3),
            height * 0.035,
            BARK,
            8,
        );
        for tier in 0..TIERS {
            let up = tier as f64 / (TIERS - 1) as f64;
            let width = height * (0.235 * (1.0 - up) + 0.035) * slim;
            let is_top = tier == TIERS - 1;
            let (count, reach) = if is_top { (1, 0.0) } else { (5, width * 0.52) };
            for at in 0..count {
                let (sine, cosine) = (f64::from(at) * TAU / 5.0 + tier as f64 * 0.7).sin_cos();
                let up = height * (0.24 + 0.68 * up);
                tufts.push(Tuft {
                    at: foot + Spot(cosine * reach, sine * reach, up),
                    width: width * 0.62,
                    height: height * 0.085,
                });
            }
        }
        scene.leaves(&tufts, &kind.leaves(), chance, 0.017, 1.0);
        return;
    }
    let mut lean = || chance.between(-0.03, 0.03) * height;
    let fork = foot + Spot(lean(), lean(), height * 0.5);
    let bark = if kind == Birch { 0xc9_c3b4 } else { BARK };
    scene.cone(foot, fork, (height * 0.042, height * 0.026), bark, 8);
    let radius = height * 0.21 * slim;
    let at = |dx: f64, dy: f64, up: f64| Spot(fork.0 + dx, fork.1 + dy, height * up);
    tufts.push(Tuft {
        at: at(0.0, 0.0, 0.7),
        width: radius * 1.18,
        height: radius * 1.2,
    });
    let start = chance.between(0.0, TAU);
    for side in 0..6 {
        let angle = start + f64::from(side) * TAU / 6.0 + chance.between(-0.25, 0.25);
        let width = radius * chance.between(0.66, 0.92);
        let reach = radius * chance.between(0.72, 0.98);
        let up = chance.between(0.5, 0.74);
        tufts.push(Tuft {
            at: at(angle.cos() * reach, angle.sin() * reach, up),
            width,
            height: width * 0.92,
        });
    }
    tufts.push(Tuft {
        at: at(0.0, 0.0, 0.88),
        width: radius * 0.7,
        height: radius * 0.6,
    });
    scene.leaves(&tufts, &kind.leaves(), chance, 0.021, 1.0);
}

pub fn shrub(
    scene: &mut Scene,
    (x, y): (f64, f64),
    size: f64,
    kind: Tree,
    flowers: Option<Rgb>,
    chance: &mut Chance,
) {
    let mut tufts = [0; 3].map(|_| {
        let mut part = |low, high| size * chance.between(low, high);
        Tuft {
            at: Spot(x + part(-0.5, 0.5), y + part(-0.5, 0.5), part(0.5, 0.75)),
            width: part(0.55, 0.8),
            height: part(0.55, 0.75),
        }
    });
    scene.leaves(&tufts, &kind.leaves(), chance, 0.015, 1.0);
    if let Some(color) = flowers {
        for tuft in &mut tufts {
            tuft.width *= 1.05;
            tuft.height *= 1.05;
        }
        scene.leaves(&tufts, &[color], chance, 0.012, 0.16);
    }
}

pub fn hedge(scene: &mut Scene, xs: Span, ys: Span, height: f64, chance: &mut Chance) {
    let size = Spot(xs.1 - xs.0, ys.1 - ys.0, 0.0);
    let is_wide = size.0 > size.1;
    let (length, width) = if is_wide {
        (size.0, size.1)
    } else {
        (size.1, size.0)
    };
    let count = (length / (width * 0.75)).round().max(2.0) as usize;
    let tufts = (0..count).map(|at| {
        let share = (at as f64 + 0.5) / count as f64;
        let (dx, dy) = if is_wide { (share, 0.5) } else { (0.5, share) };
        Tuft {
            at: Spot(xs.0 + size.0 * dx, ys.0 + size.1 * dy, height * 0.5),
            width: width * 0.62,
            height: height * 0.56,
        }
    });
    let tufts: Vec<_> = tufts.collect();
    scene.leaves(&tufts, &Oak.leaves(), chance, 0.014, 0.8);
}

/// The plants along streets and in forests.
pub fn plant(scene: &mut Scene, name: &str, style: usize) {
    const KINDS: [Tree; 10] = [
        Oak, Maple, Birch, Maple, Autumn, Oak, Blossom, Birch, Red, Maple,
    ];
    const FLOWERS: [Rgb; 5] = [0xf3_a3b9, 0xff_f2cf, 0xf5_cb45, 0xc5_8ad3, 0xef_7d5d];
    let mut chance = Chance::of(name, style);
    let chance = &mut chance;
    let kind = |at: usize| KINDS[(style + at) % 10];
    let is_second = name.ends_with('2');
    let taller = (style % 5) as f64;
    match name {
        "tree_street_young_01" | "tree_street_young_02" => {
            let height = 0.36 + 0.016 * taller + if is_second { 0.03 } else { 0.0 };
            let kind = kind(if is_second { 3 } else { 0 });
            slim_tree(scene, (0.0, 0.0), height, kind, 0.82, chance);
        }
        "tree_street_mature_01" | "tree_street_mature_02" => {
            let kind = kind(if is_second { 5 } else { 1 });
            tree(scene, (0.0, 0.0), 0.52 + 0.02 * taller, kind, chance);
        }
        "tree_large_01" => {
            for (at, place) in [(-0.2, 0.18), (0.22, 0.1), (-0.02, -0.22)]
                .into_iter()
                .enumerate()
            {
                let height = chance.between(0.42, 0.62);
                tree(scene, place, height, kind(at * 3), chance);
            }
        }
        "tree_large_02" => {
            for place in [(0.0, 0.24), (-0.25, -0.02), (0.24, -0.02), (0.02, -0.25)] {
                let height = chance.between(0.44, 0.74);
                tree(scene, place, height, Pine, chance);
            }
        }
        "tree_large_03" => {
            for (at, place) in [(-0.22, 0.12), (0.2, 0.2), (0.12, -0.2)]
                .into_iter()
                .enumerate()
            {
                let height = chance.between(0.44, 0.66);
                let kind = if (at + style) % 2 == 1 { Pine } else { kind(0) };
                tree(scene, place, height, kind, chance);
            }
        }
        _ => {
            for at in 0..if is_second { 6 } else { 4 } {
                let angle = at as f64 * TAU / 5.0 + chance.between(0.0, 1.0);
                let reach = if at == 0 {
                    0.0
                } else {
                    chance.between(0.09, 0.17)
                };
                let place = (angle.cos() * reach, angle.sin() * reach);
                let flowers = (is_second || at % 2 == 1).then(|| FLOWERS[(style + at) % 5]);
                let size = chance.between(0.04, 0.062);
                shrub(scene, place, size, KINDS[(style + at) % 4], flowers, chance);
            }
        }
    }
}
