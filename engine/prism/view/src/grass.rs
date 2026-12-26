//! Which cells near the camera have grass, and how much. The shader makes the blades.

use std::collections::BTreeMap;

use glam::{Vec2, Vec3};

use crate::land::{Cover, FINE, Land};
use crate::lists::Sight;

/// Tufts on a cell right before the camera, as in the shader.
const MOST: f32 = 2000.0;
/// Where half of them are left, in cells away.
const HALF: f32 = 2.0;
/// Where the last ones end.
pub const FAR: f32 = 10.0;
/// Up to where blades bend. Farther away, each is one triangle.
const BENT: f32 = 1.5;
const BLADES: u32 = 6;
/// The highest blade, moved as far as the wind can.
const TALLEST: f32 = 0.06;
/// Steps of the ground at the edges of a cell and between them.
const STEPS: usize = FINE + 1;
/// Numbers for the ground of a cell: heights, and how wild its corners are.
const GROUND: usize = STEPS * STEPS + 4;
/// Bytes for a cell: its column, its row, how many corners its blades have, and its ground.
pub const PATCH_SIZE: usize = 4 * (4 + GROUND + 3);

/// Where something stands that has a floor of its own: its middle and half of how wide it is.
pub type Pad = [f32; 3];
/// By column and row.
pub type Pads = BTreeMap<(i32, i32), Pad>;

/// The grass of one cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub column: i32,
    pub row: i32,
    pub is_bent: bool,
    pub tufts: u32,
    ground: [f32; GROUND],
    pad: Pad,
}

impl Patch {
    /// How many corners each blade has.
    fn corners(&self) -> u32 {
        if self.is_bent { 9 } else { 3 }
    }

    /// How many corners all its blades have.
    pub fn count(&self) -> u32 {
        self.tufts * BLADES * self.corners()
    }

    pub fn bytes(&self) -> impl Iterator<Item = u8> + '_ {
        let whole = [self.column, self.row, self.corners() as i32, 0].map(i32::to_le_bytes);
        let (heights, wild) = self.ground.split_at(STEPS * STEPS);
        let ground = heights.iter().chain(&self.pad).chain(wild);
        let ground = ground.copied().map(f32::to_le_bytes);
        whole.into_iter().chain(ground).flatten()
    }
}

/// Remembers the ground of cells that are near the camera, which stays the same.
#[derive(Debug, Default)]
pub struct Grass {
    ground: BTreeMap<(i32, i32), [f32; GROUND]>,
}

fn share(away: f32) -> f32 {
    1.0 / (1.0 + (away / HALF) * (away / HALF))
}

fn ground(land: &Land, (column, row): (i32, i32), is_beyond: bool) -> [f32; GROUND] {
    let spot = |x: usize, y: usize| {
        let (x, y) = (x as f32 / FINE as f32, y as f32 / FINE as f32);
        Vec2::new(column as f32 - 0.5 + x, 0.5 - row as f32 - y)
    };
    let mut all = [0.0; GROUND];
    for (at, height) in all[..STEPS * STEPS].iter_mut().enumerate() {
        *height = land.height(spot(at % STEPS, at / STEPS));
    }
    if is_beyond {
        for (at, wild) in all[GROUND - 4..].iter_mut().enumerate() {
            let here = land.beyond.at(spot(at % 2 * FINE, at / 2 * FINE));
            *wild = if here.wet > 0.0 {
                here.wet
            } else {
                -here.forest
            };
        }
    }
    all
}

impl Grass {
    /// Forgets the ground, as it is another one now.
    pub fn clear(&mut self) {
        self.ground.clear();
    }

    /// The cells with grass that are seen, the nearest first.
    pub fn patches(&mut self, land: &Land, pads: &Pads, eye: Vec3, sight: &Sight) -> Vec<Patch> {
        let (width, height) = land.size();
        let (middle, down) = (eye.x.round() as i32, -eye.y.round() as i32);
        let reach = FAR.ceil() as i32 + 1;
        // Only what was near a moment ago is worth remembering.
        self.ground.retain(|&(column, row), _| {
            (column - middle).abs() <= 2 * reach && (row - down).abs() <= 2 * reach
        });
        let mut patches = Vec::new();
        for row in down - reach..=down + reach {
            for column in middle - reach..=middle + reach {
                let is_on =
                    column >= 0 && row >= 0 && (column as usize) < width && (row as usize) < height;
                let grows = !is_on
                    || matches!(
                        land.covers()[row as usize * width + column as usize],
                        Cover::Grass | Cover::Forest
                    );
                let at = Vec2::new(column as f32, -row as f32);
                let half = Vec2::splat(0.5);
                let flat = eye.truncate();
                if !grows || (flat.clamp(at - half, at + half) - flat).length() >= FAR {
                    continue;
                }
                let ground = *self
                    .ground
                    .entry((column, row))
                    .or_insert_with(|| ground(land, (column, row), !is_on));
                let heights = &ground[..STEPS * STEPS];
                let lowest = heights.iter().copied().fold(f32::INFINITY, f32::min);
                let highest = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                // Blades lean over the edges of their cell.
                let half = half + TALLEST;
                let low = (at - half).extend(lowest - 0.01);
                let high = (at + half).extend(highest + TALLEST);
                let away = (eye.clamp(low, high) - eye).length();
                if away >= FAR || !sight.sees(low, high) {
                    continue;
                }
                let patch = Patch {
                    column,
                    row,
                    is_bent: away < BENT,
                    tufts: (MOST * share(away)).ceil() as u32,
                    ground,
                    pad: pads.get(&(column, row)).copied().unwrap_or_default(),
                };
                patches.push((away, patch));
            }
        }
        patches.sort_by(|a, b| a.0.total_cmp(&b.0));
        patches.into_iter().map(|it| it.1).collect()
    }
}

#[cfg(test)]
mod tests {
    use prism_city::city::City;

    use super::*;
    use crate::camera::Camera;
    use crate::land::tests_land;
    use crate::on_ground;

    fn seen(land: &Land, camera: &Camera) -> (Vec3, Vec<Patch>) {
        let eye = camera.eye(land, 1.7);
        let sight = Sight::of(&eye.matrix());
        (
            eye.at,
            Grass::default().patches(land, &Pads::new(), eye.at, &sight),
        )
    }

    #[test]
    fn grass_is_only_near_the_camera() {
        let land = tests_land(50, 35);
        let camera = |distance| Camera::over(on_ground(25.0, 17.0), distance);
        assert_eq!(seen(&land, &camera(40.0)).1, []);
        let (eye, near) = seen(&land, &camera(4.0));
        assert!(near.len() > 5, "{}", near.len());
        for patch in &near {
            let at = on_ground(patch.column.into(), patch.row.into());
            assert!((at - eye.truncate()).length() < FAR + 1.0);
        }
        let tufts: Vec<_> = near.iter().map(|it| it.tufts).collect();
        assert!(tufts.is_sorted_by(|a, b| a >= b), "{tufts:?}");
    }

    #[test]
    fn grass_grows_on_meadows_and_in_forests_only() {
        let mut lines = include_str!("../../game/tests/saves/towns.jsonl").lines();
        let line = lines.next().expect("a town");
        let town: serde_json::Value = serde_json::from_str(line).expect("JSON");
        let town = City::load(town["save"].to_string().as_bytes()).expect("a good save");
        let valley = City::mountain_valley().ok().expect("the valley");
        for city in [town, valley] {
            let land = Land::of(&city, 1.5);
            let (width, height) = land.size();
            let (mut bare, mut green) = (0, 0);
            for y in 0..height {
                for x in (y % 5..width).step_by(5) {
                    let camera = Camera::over(on_ground(x as f64, y as f64), 2.0);
                    let (_, patches) = seen(&land, &camera);
                    let here = (x as i32, y as i32);
                    let is_there = patches.iter().any(|it| (it.column, it.row) == here);
                    let cover = land.covers()[y * width + x];
                    let grows = matches!(cover, Cover::Grass | Cover::Forest);
                    assert_eq!(is_there, grows, "{x} {y} {cover:?}");
                    *(if grows { &mut green } else { &mut bare }) += 1;
                }
            }
            assert!(bare > 5 && green > 5, "{bare} {green}");
        }
    }

    #[test]
    fn a_picture_never_has_too_much_grass() {
        let land = tests_land(50, 35);
        let mut most = 0;
        for tilt in [-1.0, 0.0, 1.0] {
            for distance in [0.4, 1.0, 2.0, 4.0, 8.0] {
                for turn in 0..8 {
                    let mut camera = Camera::over(on_ground(20.0, 20.0), distance);
                    camera.tilt_by(tilt);
                    camera.turn_by(turn as f32 * 0.8);
                    let (_, patches) = seen(&land, &camera);
                    most = most.max(patches.iter().map(|it| it.count() / 3).sum());
                }
            }
        }
        assert!((50_000..400_000).contains(&most), "{most}");
    }

    #[test]
    fn grass_stands_on_the_ground_on_the_map_and_beyond_it() {
        let land = tests_land(50, 35);
        let (_, patches) = seen(&land, &Camera::over(on_ground(0.0, 17.0), 5.0));
        let is_out = |it: &&Patch| it.column < 0;
        assert!(patches.iter().any(|it| is_out(&it)));
        assert!(patches.iter().any(|it| !is_out(&it)));
        for patch in &patches {
            // The middle of a cell is one of its steps.
            let middle = patch.ground[STEPS * STEPS / 2];
            let at = on_ground(patch.column.into(), patch.row.into());
            assert_eq!(middle, land.height(at));
            assert_eq!(patch.bytes().count(), PATCH_SIZE);
        }
    }
}
