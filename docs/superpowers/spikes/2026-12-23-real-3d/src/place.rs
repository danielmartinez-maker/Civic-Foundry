//! The map: land, water, a made-up city, trees and cars.
use glam::{Vec2, Vec3, vec2, vec3};
pub const FINE: usize = 4;
pub const UP: f32 = 1.5 / 15.0;
pub struct Static { pub model: usize, pub at: Vec3, pub turn: f32, pub scale: f32, pub seed: f32 }
pub struct Car { pub model: usize, pub from: f32, pub to: f32, pub row: f32, pub lane: f32, pub start: f32, pub speed: f32, pub seed: f32 }
pub struct Place { pub w: usize, pub h: usize, pub heights: Vec<f32>, pub surface: Vec<f32>, pub wet: Vec<f32>, pub kinds: Vec<u8>, pub statics: Vec<Static>, pub cars: Vec<Car>, pub center: Vec2, pub buildings: usize }
pub fn hash(x: i32, y: i32, k: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ k.wrapping_mul(2_147_483_647);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177); h ^= h >> 16; h = h.wrapping_mul(2_246_822_519); h ^= h >> 13;
    (h & 0xff_ffff) as f32 / 16_777_216.0
}
fn noise(p: Vec2, k: u32) -> f32 {
    let i = p.floor(); let f = p - i; let u = f * f * (3.0 - 2.0 * f); let at = |a: i32, b: i32| hash(i.x as i32 + a, i.y as i32 + b, k);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(l(at(0, 0), at(1, 0), u.x), l(at(0, 1), at(1, 1), u.x), u.y)
}
pub fn fbm(p: Vec2, k: u32) -> f32 { noise(p, k) * 0.5 + noise(p * 2.03, k + 1) * 0.25 + noise(p * 4.1, k + 2) * 0.15 + noise(p * 8.2, k + 3) * 0.1 }
fn step(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// A smooth surface through a grid of cells whose values are at their middle.
fn smooth(v: &[f32], w: usize, h: usize, p: Vec2) -> f32 {
    let q = p - 0.5; let i = q.floor(); let f = q - i;
    let b = |t: f32| [(1.0 - t).powi(3) / 6.0, (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0, (-3.0 * t * t * t + 3.0 * t * t + 3.0 * t + 1.0) / 6.0, t * t * t / 6.0];
    let (bx, by) = (b(f.x), b(f.y)); let mut sum = 0.0;
    for (j, wy) in by.iter().enumerate() { for (k, wx) in bx.iter().enumerate() {
        let x = (i.x as i32 + k as i32 - 1).clamp(0, w as i32 - 1) as usize; let y = (i.y as i32 + j as i32 - 1).clamp(0, h as i32 - 1) as usize;
        sum += wx * wy * v[y * w + x];
    } }
    sum
}
impl Place {
    pub fn height(&self, p: Vec2) -> f32 {
        let n = self.w * FINE + 1; let q = (p * FINE as f32).clamp(Vec2::ZERO, vec2((self.w * FINE) as f32 - 0.01, (self.h * FINE) as f32 - 0.01));
        let i = q.floor(); let f = q - i; let k = i.y as usize * n + i.x as usize; let v = &self.heights;
        (v[k] * (1.0 - f.x) + v[k + 1] * f.x) * (1.0 - f.y) + (v[k + n] * (1.0 - f.x) + v[k + n + 1] * f.x) * f.y
    }
    pub fn new(rw: usize, rh: usize, raster: &[[f32; 2]], kinds_of: &[u32], tops: &[f32]) -> Self {
        let (w, h) = (rw * 2, rh * 2);
        let low = raster.iter().map(|r| r[0]).fold(f32::MAX, f32::min);
        // North is up, so rows go the other way.
        let mut ground = vec![0.0; rw * rh]; let mut water = vec![0.0; rw * rh];
        for y in 0..rh { for x in 0..rw { let r = raster[(rh - 1 - y) * rw + x]; ground[y * rw + x] = (r[0] - low) * UP + 2.0; water[y * rw + x] = r[1]; } }
        let mut level = ground.clone(); let mut known: Vec<f32> = water.clone();
        for _ in 0..10 { let (l, k) = (level.clone(), known.clone()); for y in 0..rh { for x in 0..rw {
            let (mut s, mut n) = (0.0, 0.0);
            for b in y.saturating_sub(1)..(y + 2).min(rh) { for a in x.saturating_sub(1)..(x + 2).min(rw) { let m = k[b * rw + a]; s += l[b * rw + a] * m; n += m; } }
            if n > 0.0 { level[y * rw + x] = s / n; known[y * rw + x] = 1.0; }
        } } }
        // The city.
        let slope = |x: usize, y: usize| { let (x, y) = (x.clamp(1, rw - 2), y.clamp(1, rh - 2)); vec2(ground[y * rw + x + 1] - ground[y * rw + x - 1], ground[(y + 1) * rw + x] - ground[(y - 1) * rw + x]).length() / 4.0 };
        let center = vec2(91.0, 46.0);
        let ok = |x: usize, y: usize| { let p = vec2(x as f32 + 0.5, y as f32 + 0.5); x > 3 && y > 3 && x < w - 4 && y < h - 4 && slope(x / 2, y / 2) < 0.13 && smooth(&water, rw, rh, p / 2.0) < 0.04 };
        let mut near: Vec<(f32, usize, usize)> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| ok(x, y)).map(|(x, y)| ((vec2(x as f32, y as f32) - center).length() + 9.0 * fbm(vec2(x as f32, y as f32) * 0.08, 5), x, y)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut kinds = vec![0u8; w * h]; let mut buildings = 0;
        for &(_, x, y) in &near { let street = y % 4 == 0 || x % 7 == 0; let is_home = y % 4 != 2; kinds[y * w + x] = if street { 2 } else if is_home { 3 } else { 1 }; if !street && is_home { buildings += 1; } if buildings >= 5000 { break; } }
        let mut unit: Vec<f32> = (0..w * h).map(|i| smooth(&ground, rw, rh, vec2((i % w) as f32 + 0.5, (i / w) as f32 + 0.5) / 2.0)).collect();
        let raw = unit.clone();
        for _ in 0..14 { let old = unit.clone(); for y in 1..h - 1 { for x in 1..w - 1 { if kinds[y * w + x] != 0 { let i = y * w + x; unit[i] = (old[i] * 2.0 + old[i - 1] + old[i + 1] + old[i - w] + old[i + w]) / 6.0; } } } }
        let lift: Vec<f32> = unit.iter().zip(&raw).map(|(a, b)| a - b).collect();
        let is_built = |x: i32, y: i32| x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && kinds[y as usize * w + x as usize] == 3;
        let n = w * FINE + 1; let m = h * FINE + 1;
        let (mut heights, mut surface, mut wet) = (vec![0.0; n * m], vec![0.0; n * m], vec![0.0; n * m]);
        for j in 0..m { for i in 0..n {
            let p = vec2(i as f32, j as f32) / FINE as f32; let k = j * n + i;
            let bend = vec2(fbm(p * 0.45, 20), fbm(p * 0.45, 30)) - 0.5;
            let wetness = smooth(&water, rw, rh, (p + bend * 1.8) / 2.0);
            let base = smooth(&ground, rw, rh, p / 2.0) + smooth(&lift, w, h, p);
            let e = 0.6; let g = vec2(smooth(&ground, rw, rh, (p + vec2(e, 0.0)) / 2.0), smooth(&ground, rw, rh, (p + vec2(0.0, e)) / 2.0)) - smooth(&ground, rw, rh, p / 2.0);
            let steep = g.length() / e;
            let ridge = 1.0 - (2.0 * fbm(p * 0.35 + bend * 1.5, 40) - 1.0).abs() * 2.0;
            let rough = step(0.18, 0.7, steep) * (ridge * 2.0 + (fbm(p * 1.6, 50) - 0.5) * 1.3) + step(0.05, 0.25, steep) * (fbm(p * 0.9, 60) - 0.5) * 0.8;
            let mut z = base + rough;
            let s = smooth(&level, rw, rh, p / 2.0);
            surface[k] = s; wet[k] = wetness;
            let t = step(0.1, 0.45, wetness); z = z * (1.0 - t) + s.min(z.max(s - 0.02)) * t; z -= step(0.4, 0.9, wetness) * 1.1;
            let (x, y) = ((i / FINE) as i32, (j / FINE) as i32);
            let inside = i % FINE != 0 && j % FINE != 0;
            if inside && is_built(x, y) { z = unit[y as usize * w + x as usize] - 0.012; }
            else if !inside { let cells = [(x, y), (x - i32::from(i % FINE == 0), y), (x, y - i32::from(j % FINE == 0)), (x - i32::from(i % FINE == 0), y - i32::from(j % FINE == 0))]; let mut least = z; for (a, b) in cells { if is_built(a, b) { least = least.min(unit[b as usize * w + a as usize] - 0.03); } } z = least; }
            heights[k] = z;
        } }
        let group = |k: u32| (0..kinds_of.len()).filter(|&i| kinds_of[i] == k).collect::<Vec<_>>();
        let groups: Vec<_> = (0..7).map(group).collect();
        let mut trees = groups[5].clone(); trees.sort_by(|a, b| tops[*b].total_cmp(&tops[*a]));
        let mut place = Self { w, h, heights, surface, wet, kinds, statics: vec![], cars: vec![], center, buildings };
        let pick = |g: &[usize], r: f32| g[(r * g.len() as f32) as usize % g.len()];
        for y in 0..h { for x in 0..w {
            let (i, j) = (x as i32, y as i32); let mid = vec2(x as f32 + 0.5, y as f32 + 0.5); let r = |k| hash(i, j, k);
            match place.kinds[y * w + x] {
                3 => {
                    let d = (mid - center).length() + 6.0 * (fbm(mid * 0.12, 70) - 0.5) * 2.0;
                    let g = if d < 11.0 { 3 } else if d < 21.0 { if r(1) < 0.2 { 1 } else { 2 } } else if mid.x > center.x + 24.0 && mid.y < 44.0 { 4 } else if r(1) < 0.1 { 1 } else { 0 };
                    let turn = if y % 4 == 1 { 0.0 } else { std::f32::consts::PI };
                    place.statics.push(Static { model: pick(&groups[g], r(2)), at: vec3(mid.x, mid.y, unit[y * w + x]), turn, scale: 1.0, seed: r(3) });
                }
                1 => for k in 0..3 { let p = mid + vec2(k as f32 * 0.32 - 0.32, r(8 + k) * 0.6 - 0.3); let z = place.height(p); place.statics.push(Static { model: pick(&trees, r(20 + k)), at: vec3(p.x, p.y, z - 0.01), turn: r(30 + k) * 6.28, scale: 0.8 + 0.5 * r(40 + k), seed: r(50 + k) }); },
                2 => {}
                _ => {
                    let forest = step(0.45, 0.6, fbm(mid * 0.055, 80) * 0.7 + fbm(mid * 0.3, 90) * 0.3);
                    for k in 0..4u32 { let p = vec2(x as f32 + r(100 + k), y as f32 + r(110 + k)); 
                        if r(120 + k) > 0.03 + forest * 0.9 { continue; }
                        let z = place.height(p); let e = 0.5; let s = vec2(place.height(p + vec2(e, 0.0)) - z, place.height(p + vec2(0.0, e)) - z).length() / e;
                        let at = p * FINE as f32; let wetness = place.wet[at.y as usize * n + at.x as usize];
                        if s > 0.75 || wetness > 0.2 || z > 58.0 + 10.0 * r(130 + k) { continue; }
                        place.statics.push(Static { model: pick(&trees, r(140 + k)), at: vec3(p.x, p.y, z - 0.03), turn: r(150 + k) * 6.28, scale: 1.1 + 0.9 * r(160 + k), seed: r(170 + k) });
                    }
                }
            }
        } }
        for y in (0..h).step_by(4) { let mut x = 0; while x < w { if place.kinds[y * w + x] != 2 { x += 1; continue; } let from = x; while x < w && place.kinds[y * w + x] == 2 { x += 1; } let len = (x - from) as f32; if len < 4.0 { continue; }
            for k in 0..(len * 0.8) as i32 { let r = |s| hash(k, (y * w + from) as i32, s); place.cars.push(Car { model: pick(&groups[6], r(1)), from: from as f32, to: x as f32, row: y as f32 + 0.5, lane: if r(2) < 0.5 { 1.0 } else { -1.0 }, start: r(3) * len, speed: 0.55 + 0.35 * r(5), seed: r(4) }); } } }
        for k in &mut place.kinds { if *k == 3 { *k = 1; } }
        place
    }
}
