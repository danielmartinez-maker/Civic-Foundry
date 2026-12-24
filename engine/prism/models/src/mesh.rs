//! One model as triangles, in versions for growing distance.

use std::collections::HashMap;

use prism_art::color::{Finish, Rgb};
use prism_art::scene::{Dye, Part, Scene, Skin, Spot};

/// How many versions each model has. The first has all details.
pub const LEVELS: usize = 4;
/// How far from its middle a model can reach, in cells.
pub const SPAN: f64 = 4.0;

/// Parts smaller than the first number are left out, and corners of round things move onto a
/// grid as wide as the second. Both in cells.
const SOLID: [(f64, f64); LEVELS] = [(0.0, 0.0), (0.05, 0.03), (0.11, 0.06), (0.3, 0.15)];
const PLANT: [(f64, f64); LEVELS] = [(0.0, 0.0), (0.02, 0.05), (0.05, 0.11), (0.1, 0.2)];

/// What a part is made of after the finishes of [`Finish`].
const LEAVES: u8 = 8;
const LAWN: u8 = 9;
/// Of lawns, whose pattern the graphics card paints.
const GRASS: Rgb = 0x7a_9a4c;

/// A corner as the graphics card gets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Vertex {
    /// Shares of [`SPAN`], of 32767.
    pub at: [i16; 3],
    /// What it is made of, and which of the three dyes it takes, from 1.
    pub finish: u8,
    pub dye: u8,
    pub normal: [i8; 3],
    pub color: [u8; 3],
}

impl Vertex {
    pub const SIZE: usize = 16;

    pub fn bytes(&self) -> [u8; Self::SIZE] {
        let [x, y, z] = self.at.map(i16::to_le_bytes);
        let [nx, ny, nz] = self.normal.map(|it| it.to_le_bytes()[0]);
        let [red, green, blue] = self.color;
        let (finish, dye) = (self.finish, self.dye);
        [
            x[0], x[1], y[0], y[1], z[0], z[1], finish, dye, nx, ny, nz, 0, red, green, blue, 255,
        ]
    }
}

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    /// Shared by all versions.
    pub vertices: Vec<Vertex>,
    /// Three for each triangle, counterclockwise from outside.
    pub levels: [Vec<u32>; LEVELS],
    /// How far it reaches to the sides and up from the middle of its foot, in cells.
    pub radius: f32,
    pub top: f32,
}

#[derive(Default)]
struct Maker {
    mesh: Mesh,
    known: HashMap<Vertex, u32>,
}

impl Mesh {
    pub fn of(scene: &Scene, is_plant: bool) -> Self {
        let mut maker = Maker::default();
        let steps = if is_plant { PLANT } else { SOLID };
        let whole = Bounds::of(scene.parts.iter().flat_map(|it| &it.corners));
        for (level, (least, grid)) in steps.into_iter().enumerate() {
            // A low shrub would become flat on the grid of a tree.
            let grid = grid.min(whole.shortest() * (0.1 + 0.12 * level as f64));
            for part in &scene.parts {
                let own = Bounds::of(&part.corners);
                // What reaches farthest keeps the outline of the model.
                let is_small = own.longest() < least && !own.reaches(&whole);
                if !is_small || matches!(part.skin, Skin::Leaves(_)) {
                    maker.add(scene, part, grid, level);
                }
            }
        }
        maker.stretch();
        let mut mesh = maker.mesh;
        for level in 1..LEVELS {
            // Small things may not get any simpler.
            if mesh.levels[level].len() > mesh.levels[level - 1].len() {
                mesh.levels[level] = mesh.levels[level - 1].clone();
            }
        }
        let far = |it: &Spot| (it.0 * it.0 + it.1 * it.1).sqrt();
        let corners = || scene.parts.iter().flat_map(|it| &it.corners);
        mesh.radius = corners().map(far).fold(0.0, f64::max) as f32;
        mesh.top = whole.high[2] as f32;
        mesh
    }

    /// From where to where a version reaches along each axis.
    pub fn bounds(&self, level: usize) -> Option<[(f32, f32); 3]> {
        let mut bounds = [(f32::INFINITY, f32::NEG_INFINITY); 3];
        for &at in &self.levels[level] {
            for (axis, bound) in bounds.iter_mut().enumerate() {
                let value = f32::from(self.vertices[at as usize].at[axis]) / 32767.0 * SPAN as f32;
                *bound = (bound.0.min(value), bound.1.max(value));
            }
        }
        (!self.levels[level].is_empty()).then_some(bounds)
    }
}

struct Bounds {
    low: [f64; 3],
    high: [f64; 3],
}

impl Bounds {
    fn of<'a>(corners: impl IntoIterator<Item = &'a Spot>) -> Self {
        let mut bounds = Self {
            low: [f64::INFINITY; 3],
            high: [f64::NEG_INFINITY; 3],
        };
        for &Spot(x, y, z) in corners {
            for (axis, value) in [x, y, z].into_iter().enumerate() {
                bounds.low[axis] = bounds.low[axis].min(value);
                bounds.high[axis] = bounds.high[axis].max(value);
            }
        }
        bounds
    }

    fn sizes(&self) -> impl Iterator<Item = f64> {
        self.high.iter().zip(self.low).map(|(high, low)| high - low)
    }

    fn longest(&self) -> f64 {
        self.sizes().fold(0.0, f64::max)
    }

    fn shortest(&self) -> f64 {
        self.sizes().fold(f64::INFINITY, f64::min)
    }

    /// Whether it ends about where the other one ends, on any side but the lower.
    fn reaches(&self, whole: &Self) -> bool {
        const NEAR: f64 = 0.02;
        let is_high = (0..3).any(|axis| self.high[axis] > whole.high[axis] - NEAR);
        is_high || (0..2).any(|axis| self.low[axis] < whole.low[axis] + NEAR)
    }
}

fn channels(color: Rgb) -> [u8; 3] {
    let [_, red, green, blue] = color.to_be_bytes();
    [red, green, blue]
}

/// From how much light something returns to how a screen names it.
fn encoded(light: [f64; 3]) -> [u8; 3] {
    light.map(|it| {
        let it = it.clamp(0.0, 1.0);
        let shown = if it <= 0.003_130_8 {
            it * 12.92
        } else {
            1.055 * it.powf(1.0 / 2.4) - 0.055
        };
        (shown * 255.0).round() as u8
    })
}

fn number(finish: Finish) -> u8 {
    match finish {
        Finish::Matte => 0,
        Finish::Satin => 1,
        Finish::Metal => 2,
        Finish::Glass => 3,
        Finish::Water => 4,
        Finish::Siding => 5,
        Finish::Brick => 6,
        Finish::Glow => 7,
    }
}

/// As long as the area of a face, for any count of corners.
fn normal(corners: &[Spot], face: &[usize]) -> Spot {
    let first = corners[face[0]];
    let pairs = face[1..].windows(2);
    let areas = pairs.map(|pair| (corners[pair[0]] - first).cross(corners[pair[1]] - first));
    areas.fold(Spot(0.0, 0.0, 0.0), |sum, it| sum + it)
}

impl Maker {
    /// Leaves at the ends may be gone from simpler versions. What is left takes their place, so
    /// that a tree does not shrink while the camera goes away from it.
    fn stretch(&mut self) {
        for level in 1..LEVELS {
            let Some(now) = self.mesh.bounds(level) else {
                continue;
            };
            let first = self.mesh.bounds(0).expect("it has more than simpler ones");
            let is_same = |(now, before): (&(f32, f32), &(f32, f32))| {
                (now.0 - before.0).abs() < 1e-3 && (now.1 - before.1).abs() < 1e-3
            };
            if now.iter().zip(&first).all(is_same) {
                continue;
            }
            let mut moved = HashMap::new();
            for at in 0..self.mesh.levels[level].len() {
                let old = self.mesh.levels[level][at];
                let new = *moved.entry(old).or_insert_with(|| {
                    let mut vertex = self.mesh.vertices[old as usize];
                    for (axis, value) in vertex.at.iter_mut().enumerate() {
                        let ((low, high), (from, to)) = (now[axis], first[axis]);
                        let share = |it: f32| it / SPAN as f32 * 32767.0;
                        let along = (f32::from(*value) - share(low)) / share(high - low).max(1.0);
                        *value = (share(from) + along * share(to - from)).round() as i16;
                    }
                    let next = self.mesh.vertices.len() as u32;
                    *self.known.entry(vertex).or_insert_with(|| {
                        self.mesh.vertices.push(vertex);
                        next
                    })
                });
                self.mesh.levels[level][at] = new;
            }
        }
    }

    fn add(&mut self, scene: &Scene, part: &Part, grid: f64, level: usize) {
        let is_leafy = matches!(part.skin, Skin::Leaves(_));
        let is_round = part.is_smooth || is_leafy;
        let snapped = |value: f64| {
            if is_round && grid > 0.0 {
                (value / grid).round() * grid
            } else {
                value
            }
        };
        let corners = part.corners.iter();
        let corners = corners.map(|&Spot(x, y, z)| Spot(snapped(x), snapped(y), snapped(z)));
        let corners: Vec<_> = corners.collect();
        let mut around = vec![Spot(0.0, 0.0, 0.0); corners.len()];
        for face in part.faces.iter().filter(|it| it.len() > 2) {
            let normal = normal(&corners, face);
            for &at in face {
                around[at] = around[at] + normal;
            }
        }
        let (color, finish, dye) = match &part.skin {
            Skin::Plain(paint) => {
                let dye = match scene.dye_of(paint.color) {
                    None => 0,
                    Some(Dye::Main) => 1,
                    Some(Dye::Second) => 2,
                    Some(Dye::Third) => 3,
                };
                (channels(paint.color), number(paint.finish), dye)
            }
            Skin::Leaves(_) => ([0; 3], LEAVES, 0),
            Skin::Lawn(_) => (channels(GRASS), LAWN, 0),
        };
        for face in part.faces.iter().filter(|it| it.len() > 2) {
            let own = normal(&corners, face);
            if own.length() < 1e-9 {
                continue;
            }
            let own = own.unit();
            // Nobody sees the foot of what stands on the ground.
            if own.2 < -0.95 && face.iter().all(|&at| corners[at].2 < 0.02) {
                continue;
            }
            let places: Vec<_> = face
                .iter()
                .map(|&at| {
                    let color = match &part.skin {
                        Skin::Leaves(lights) => encoded(lights[at]),
                        _ => color,
                    };
                    let normal = if is_round { around[at].unit() } else { own };
                    self.place(corners[at], normal, (color, finish, dye))
                })
                .collect();
            for (step, pair) in places[1..].windows(2).enumerate() {
                let [a, b, c] = [face[0], face[step + 1], face[step + 2]].map(|at| corners[at]);
                if (b - a).cross(c - a).length() > 1e-10 {
                    self.mesh.levels[level].extend([places[0], pair[0], pair[1]]);
                }
            }
        }
    }

    fn place(&mut self, at: Spot, normal: Spot, skin: ([u8; 3], u8, u8)) -> u32 {
        let share = |value: f64| {
            debug_assert!(value.abs() <= SPAN, "a model reaches {value} far");
            ((value / SPAN).clamp(-1.0, 1.0) * 32767.0).round() as i16
        };
        let (color, finish, dye) = skin;
        let vertex = Vertex {
            at: [share(at.0), share(at.1), share(at.2)],
            finish,
            dye,
            normal: [normal.0, normal.1, normal.2].map(|it| (it * 127.0).round() as i8),
            color,
        };
        let next = self.mesh.vertices.len() as u32;
        *self.known.entry(vertex).or_insert_with(|| {
            self.mesh.vertices.push(vertex);
            next
        })
    }
}
