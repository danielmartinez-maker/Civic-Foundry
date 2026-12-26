//! Which things the camera sees, and how detailed they have to be.

use std::ops::Range;

use glam::{Mat4, Vec3, Vec4};
use prism_models::LEVELS;

use crate::land::{FINE, Land};
use crate::stage::Thing;

/// Things and ground are sorted into squares this many cells wide.
pub const SQUARE: usize = 8;

/// What a camera or the sun sees: the inside of six planes.
#[derive(Clone, Copy, Debug)]
pub struct Sight([Vec4; 6]);

impl Sight {
    pub fn of(matrix: &Mat4) -> Self {
        let [x, y, z, w] = [0, 1, 2, 3].map(|at| matrix.row(at));
        Self([w + x, w - x, w + y, w - y, z, w - z])
    }

    /// The same without an end toward the light, as what is there throws shadows too.
    pub fn of_shadow(matrix: &Mat4) -> Self {
        let mut sight = Self::of(matrix);
        sight.0[4] = Vec4::W;
        sight
    }

    /// Whether some of a box may be in sight.
    pub fn sees(&self, low: Vec3, high: Vec3) -> bool {
        self.0.iter().all(|plane| {
            let normal = plane.truncate();
            let farthest = Vec3::select(normal.cmpge(Vec3::ZERO), high, low);
            normal.dot(farthest) + plane.w >= 0.0
        })
    }
}

/// What has to be known of a model to choose how to draw it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub radius: f32,
    pub top: f32,
    pub is_plant: bool,
}

impl Size {
    fn around(&self, thing: &Thing) -> (Vec3, Vec3) {
        let (wide, high) = (self.radius * thing.size, self.top * thing.size);
        (
            thing.at - Vec3::new(wide, wide, 0.1),
            thing.at + Vec3::new(wide, wide, high),
        )
    }
}

#[derive(Clone, Debug)]
struct Square {
    low: Vec3,
    high: Vec3,
    things: Range<usize>,
}

/// Things that stay where they are, by squares of the map.
#[derive(Clone, Debug, Default)]
pub struct Crowd {
    things: Vec<Thing>,
    squares: Vec<Square>,
}

/// Where a list is looked at from.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub sight: Sight,
    pub eye: Vec3,
    /// How many pixels something that is one cell high has from one cell away.
    pub focal: f32,
    /// How much simpler than for the picture itself, for shadows.
    pub simpler: usize,
}

/// Some things with the same model and the same version of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    pub model: usize,
    pub level: usize,
    pub things: Range<u32>,
}

/// The simplest version that looks the same for something this many pixels wide per cell.
fn level(pixels: f32, is_plant: bool) -> usize {
    let steps = if is_plant {
        [130.0, 42.0, 13.0]
    } else {
        [70.0, 26.0, 8.0]
    };
    steps.iter().filter(|&&it| pixels < it).count()
}

impl Look {
    fn level(&self, thing: &Thing, size: &Size) -> usize {
        let away = (thing.at - self.eye).length().max(0.05);
        let level = level(self.focal * thing.size / away, size.is_plant);
        (level + self.simpler).min(LEVELS - 1)
    }
}

impl Crowd {
    pub fn new(mut things: Vec<Thing>, sizes: &[Size]) -> Self {
        let square = |at: Vec3| {
            let side = SQUARE as f32;
            let (x, y) = ((at.x + 0.5) / side, (0.5 - at.y) / side);
            (y.floor() as i32, x.floor() as i32)
        };
        things.sort_by_key(|it| (square(it.at), it.model));
        let mut squares: Vec<Square> = Vec::new();
        let mut last = None;
        for (at, thing) in things.iter().enumerate() {
            let (low, high) = sizes[thing.model].around(thing);
            if last != Some(square(thing.at)) {
                last = Some(square(thing.at));
                let things = at..at;
                squares.push(Square { low, high, things });
            }
            let square = squares.last_mut().expect("one was just added");
            square.low = square.low.min(low);
            square.high = square.high.max(high);
            square.things.end = at + 1;
        }
        Self { things, squares }
    }

    pub fn things(&self) -> &[Thing] {
        &self.things
    }

    fn seen(&self, look: Look, sizes: &[Size]) -> impl Iterator<Item = &Thing> {
        let squares = self.squares.iter();
        let squares = squares.filter(move |it| look.sight.sees(it.low, it.high));
        let things = squares.flat_map(|it| &self.things[it.things.clone()]);
        things.filter(move |thing| {
            let (low, high) = sizes[thing.model].around(thing);
            look.sight.sees(low, high)
        })
    }
}

/// `standing` is what stands on the map, and around it, where simpler shadows are enough.
/// Adds all that is seen to `all`, sorted by what it is drawn with. Returns where it is.
pub fn choose(
    standing: [&Crowd; 2],
    moving: &[Thing],
    look: Look,
    sizes: &[Size],
    all: &mut Vec<Thing>,
) -> Vec<Batch> {
    let is_seen = |thing: &&Thing| {
        let (low, high) = sizes[thing.model].around(thing);
        look.sight.sees(low, high)
    };
    let moving = moving.iter().filter(is_seen);
    let around = Look {
        simpler: look.simpler + usize::from(look.simpler > 0),
        ..look
    };
    let looks = [look, around];
    let standing = standing.into_iter().zip(looks).flat_map(|(crowd, look)| {
        let seen = crowd.seen(look, sizes);
        seen.map(move |it| (look.level(it, &sizes[it.model]), it))
    });
    let moving = moving.map(|it| (look.level(it, &sizes[it.model]), it));
    let mut seen: Vec<_> = standing
        .chain(moving)
        .map(|(level, it)| ((it.model, level), it))
        .collect();
    seen.sort_by_key(|(what, _)| *what);
    let mut batches: Vec<Batch> = Vec::new();
    for ((model, level), thing) in seen {
        let at = all.len() as u32;
        match batches.last_mut() {
            Some(last) if (last.model, last.level) == (model, level) => last.things.end = at + 1,
            _ => batches.push(Batch {
                model,
                level,
                things: at..at + 1,
            }),
        }
        all.push(*thing);
    }
    batches
}

/// A square of the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Plot {
    /// Its first column and row in [`SQUARE`]s, if it is on the map.
    pub at: (usize, usize),
    pub low: Vec3,
    pub high: Vec3,
    pub has_water: bool,
    /// How wide the steps of its ground are.
    pub step: f32,
}

/// How far the sides of a plot reach down, which hides gaps between simpler ones.
pub const SKIRT: f32 = 1.2;

pub fn plots(land: &Land) -> Vec<Plot> {
    let (width, height) = land.size();
    let (columns, rows) = (width.div_ceil(SQUARE), height.div_ceil(SQUARE));
    let all = (0..rows).flat_map(|row| (0..columns).map(move |column| (column, row)));
    let plots = all.map(|(column, row)| {
        let side = SQUARE * FINE;
        let mut plot = Plot {
            at: (column, row),
            low: Vec3::INFINITY,
            high: Vec3::NEG_INFINITY,
            has_water: false,
            step: 1.0 / FINE as f32,
        };
        for y in row * side..=(row + 1) * side {
            for x in column * side..=(column + 1) * side {
                let at = land.point(x, y);
                plot.low = plot.low.min(at - Vec3::Z * SKIRT);
                plot.high = plot.high.max(at);
                if land.wet(x, y) > 0.0 {
                    plot.has_water = true;
                    plot.high = plot.high.max(land.water(x, y));
                }
            }
        }
        plot
    });
    plots.collect()
}

impl Plot {
    /// How far its nearest place is from somewhere.
    pub fn away(&self, from: Vec3) -> f32 {
        (from.clamp(self.low, self.high) - from).length()
    }

    /// How coarse it can be from some place.
    pub fn level(&self, look: &Look) -> usize {
        let away = self.away(look.eye);
        // At this distance, a step of the ground is 10 pixels wide.
        let first = look.focal * self.step / 10.0;
        let level = [1.0, 2.2, 4.5]
            .iter()
            .filter(|&&it| away > first * it)
            .count();
        // Coarser ground would rise above rivers.
        let coarsest = if self.has_water { 1 } else { LEVELS - 1 };
        (level + look.simpler).min(coarsest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use crate::land::tests_land;
    use crate::on_ground;

    const SIZES: [Size; 2] = [
        Size {
            radius: 0.7,
            top: 1.2,
            is_plant: false,
        },
        Size {
            radius: 0.3,
            top: 0.5,
            is_plant: true,
        },
    ];

    fn things(land: &Land) -> Vec<Thing> {
        let (width, height) = land.size();
        let cells = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let things = cells.map(|(x, y)| {
            let at = on_ground(x as f64, y as f64);
            Thing {
                model: (x + y) % 2,
                at: at.extend(land.height(at)),
                turn: 0.0,
                size: 1.0,
                dyes: [0; 3],
                tint: 0xff_ffff,
                seed: 0.0,
            }
        });
        things.collect()
    }

    fn look(camera: &Camera, land: &Land) -> (Look, Mat4) {
        let eye = camera.eye(land, 1.7);
        let matrix = eye.matrix();
        let look = Look {
            sight: Sight::of(&matrix),
            eye: eye.at,
            focal: 1080.0 / (2.0 * eye.reach.y),
            simpler: 0,
        };
        (look, matrix)
    }

    #[test]
    fn all_that_is_in_the_picture_is_drawn_once() {
        let land = tests_land(50, 35);
        let things = things(&land);
        let crowd = Crowd::new(things.clone(), &SIZES);
        for turn in 0..10 {
            let mut camera = Camera::over(on_ground(25.0, 17.0), 6.0);
            camera.turn_by(turn as f32 * 0.7);
            camera.tilt_by(if turn % 2 == 0 { -0.3 } else { 0.5 });
            let (look, matrix) = look(&camera, &land);
            let mut all = Vec::new();
            let batches = choose([&crowd, &Crowd::default()], &[], look, &SIZES, &mut all);
            for thing in &things {
                let there = matrix * thing.at.extend(1.0);
                let is_in = there.w > 0.0 && there.x.abs() < there.w && there.y.abs() < there.w;
                let count = all.iter().filter(|it| *it == thing).count();
                assert!(count <= 1 && (count == 1 || !is_in), "{thing:?}");
            }
            assert!(all.len() < things.len() / 2, "{}", all.len());
            // Each belongs to exactly one batch, with its own model.
            let mut next = 0;
            for batch in batches {
                assert_eq!(batch.things.start, next);
                next = batch.things.end;
                let own = &all[batch.things.start as usize..next as usize];
                assert!(own.iter().all(|it| it.model == batch.model));
            }
            assert_eq!(next as usize, all.len());
        }
    }

    #[test]
    fn far_things_are_simpler() {
        let land = tests_land(80, 80);
        let crowd = Crowd::new(things(&land), &SIZES);
        let camera = Camera::over(on_ground(40.0, 70.0), 2.0);
        let (look, _) = look(&camera, &land);
        let mut all = Vec::new();
        let batches = choose([&crowd, &Crowd::default()], &[], look, &SIZES, &mut all);
        for model in 0..SIZES.len() {
            let mut nearest = [f32::INFINITY; LEVELS];
            for batch in batches.iter().filter(|it| it.model == model) {
                for thing in &all[batch.things.start as usize..batch.things.end as usize] {
                    let away = (thing.at - look.eye).length();
                    nearest[batch.level] = nearest[batch.level].min(away);
                }
            }
            assert!(nearest.is_sorted(), "{nearest:?}");
            assert!(nearest[0] < 3.0 && nearest[1].is_finite(), "{nearest:?}");
        }
    }

    #[test]
    fn plots_cover_maps_of_any_size() {
        for size in [(120, 72), (50, 35), (3, 9)] {
            let land = tests_land(size.0, size.1);
            let plots = plots(&land);
            for x in 0..size.0 {
                for y in 0..size.1 {
                    let at = on_ground(x as f64, y as f64);
                    let at = at.extend(land.height(at));
                    let is_in = |it: &&Plot| at.cmpge(it.low).all() && at.cmple(it.high).all();
                    assert!(plots.iter().any(|it| is_in(&it)), "{x} {y}");
                }
            }
        }
    }
}
