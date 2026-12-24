//! All that is shown of a city, kept from one picture to the next.

use glam::{Vec2, Vec3};
use prism_city::city::City;
use prism_game::scene::art::Catalog;
use prism_models::{LEVELS, Shelf};

use crate::camera::Camera;
use crate::land::Land;
use crate::lists::{Batch, Crowd, Look, Plot, Sight, Size, choose, plots};
use crate::on_ground;
use crate::stage::{Thing, driving, standing};
use crate::sun::{Light, SHADOWS};

/// How much higher hills are than they would be true to scale.
const EXAGGERATION: f32 = 1.5;

/// The triangles of all models that were needed so far.
#[derive(Default)]
pub struct Stock {
    pub vertices: Vec<u8>,
    pub corners: Vec<u32>,
    /// Where those of each version of a model are, by its number on the shelf.
    pub models: Vec<Option<[(u32, u32); LEVELS]>>,
}

/// What a graphics card has to get anew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub models: bool,
    pub land: bool,
}

pub struct View {
    art: Catalog,
    shelf: Shelf,
    pub stock: Stock,
    sizes: Vec<Size>,
    pub land: Land,
    pub plots: Vec<Plot>,
    standing: Crowd,
    moving: Vec<Thing>,
    pub camera: Camera,
}

/// What each picture and each map of shadows shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pass {
    pub batches: Vec<Batch>,
    /// Plots and their versions.
    pub plots: Vec<(usize, usize)>,
}

/// All to draw for one picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// The maps of shadows, and then the picture.
    pub passes: [Pass; SHADOWS + 1],
    pub things: Vec<Thing>,
}

impl View {
    pub fn new(city: &City) -> Self {
        let art = Catalog::rich();
        let shelf = Shelf::new(&art);
        let land = Land::of(city, EXAGGERATION);
        let mut view = Self {
            stock: Stock {
                models: vec![None; shelf.len()],
                ..Stock::default()
            },
            sizes: vec![Size::default(); shelf.len()],
            plots: plots(&land),
            standing: Crowd::default(),
            moving: Vec::new(),
            camera: Camera::over(Vec2::ZERO, 1.0),
            art,
            shelf,
            land,
        };
        view.show(city);
        view.look_at_city(city);
        view
    }

    /// Looks at the middle of what is built, or of the map.
    pub fn look_at_city(&mut self, city: &City) {
        let (width, height) = self.land.size();
        let built = city.buildings().on_lots().keys();
        let places = built.map(|&cell| on_ground((cell % width) as f64, (cell / width) as f64));
        let count = places.len();
        let focus = if count > 0 {
            places.sum::<Vec2>() / count as f32
        } else {
            on_ground(width as f64 / 2.0, height as f64 / 2.0)
        };
        self.camera = Camera::over(self.land.nearest(focus), 18.0);
    }

    /// Follows the city. Only what is new is made.
    pub fn show(&mut self, city: &City) -> Changes {
        let mut changes = Changes::default();
        if let Some(land) = self.land.renewed(city, EXAGGERATION) {
            self.plots = plots(&land);
            self.land = land;
            changes.land = true;
        }
        let things = standing(city, &self.art, &self.shelf, &self.land);
        self.moving = driving(city, &self.art, &self.shelf, &self.land);
        for at in 0..things.len() + self.moving.len() {
            let thing = things
                .get(at)
                .unwrap_or_else(|| &self.moving[at - things.len()]);
            changes.models |= self.stock.need(&self.shelf, &mut self.sizes, thing.model);
        }
        self.standing = Crowd::new(things, &self.sizes);
        changes
    }

    /// How many things stand and how many drive.
    pub fn counts(&self) -> (usize, usize) {
        (self.standing.things().len(), self.moving.len())
    }

    pub fn models(&self) -> usize {
        self.stock.models.iter().flatten().count()
    }

    /// What to draw for a picture this many pixels large.
    pub fn frame(&self, light: &Light, size: Vec2) -> Frame {
        let eye = self.camera.eye(&self.land, size.x / size.y);
        let focal = size.y / (2.0 * eye.reach.y);
        let mut frame = Frame {
            passes: Default::default(),
            things: Vec::new(),
        };
        let shadows = light.shadows(&eye);
        for (at, pass) in frame.passes.iter_mut().enumerate() {
            let sight = match shadows.get(at) {
                Some(matrix) => Sight::of_shadow(matrix),
                None => Sight::of(&eye.matrix()),
            };
            let look = Look {
                sight,
                eye: eye.at,
                focal,
                // Only the nearest shadows are sharp enough to show small parts.
                simpler: match at {
                    0 => 1,
                    _ if at < SHADOWS => 2,
                    _ => 0,
                },
            };
            pass.batches = choose(
                &self.standing,
                &self.moving,
                look,
                &self.sizes,
                &mut frame.things,
            );
            let plots = self.plots.iter().enumerate();
            let plots = plots.filter(|(_, it)| look.sight.sees(it.low, it.high));
            pass.plots = plots.map(|(at, it)| (at, it.level(&look))).collect();
        }
        frame
    }

    /// The column and row of what is seen at a place in the picture, from -1 on the left and at
    /// the bottom to 1. That is the cell of a building, also where its roof hides other cells.
    pub fn pick(&self, pointer: Vec2, aspect: f32) -> Option<(usize, usize)> {
        let eye = self.camera.eye(&self.land, aspect);
        let way = eye.ray(pointer);
        let ground = self.land.hit(eye.at, way);
        let mut nearest = ground.map_or(f32::INFINITY, |it| (it - eye.at).length());
        let mut place = ground;
        for thing in self.standing.things() {
            if self.shelf.is_plant(thing.model) {
                continue;
            }
            // Roofs and signs may reach over the lot, but belong to it.
            let size = &self.sizes[thing.model];
            let wide = Vec2::splat((size.radius * thing.size).min(0.46));
            let low = thing.at - wide.extend(0.0);
            let high = thing.at + wide.extend(size.top * thing.size);
            if let Some(away) = enter(eye.at, way, low, high).filter(|&it| it < nearest) {
                nearest = away;
                place = Some(thing.at);
            }
        }
        self.land.cell_at(place?.truncate())
    }
}

impl Stock {
    /// Makes a model unless it is there already. Returns whether it was made.
    fn need(&mut self, shelf: &Shelf, sizes: &mut [Size], model: usize) -> bool {
        if self.models[model].is_some() {
            return false;
        }
        let mesh = shelf.mesh(model);
        let first = (self.vertices.len() / prism_models::Vertex::SIZE) as u32;
        self.vertices
            .extend(mesh.vertices.iter().flat_map(|it| it.bytes()));
        self.models[model] = Some(mesh.levels.map(|corners| {
            let from = self.corners.len() as u32;
            self.corners.extend(corners.iter().map(|it| first + it));
            (from, self.corners.len() as u32)
        }));
        sizes[model] = Size {
            radius: mesh.radius,
            top: mesh.top,
            is_plant: shelf.is_plant(model),
        };
        true
    }
}

/// How far away a line enters a box.
fn enter(from: Vec3, way: Vec3, low: Vec3, high: Vec3) -> Option<f32> {
    let (a, b) = ((low - from) / way, (high - from) / way);
    let (start, end) = (a.min(b).max_element(), a.max(b).min_element());
    (start <= end && end > 0.0).then_some(start.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town() -> City {
        let line = include_str!("../../game/tests/saves/towns.jsonl")
            .lines()
            .next();
        let town: serde_json::Value = serde_json::from_str(line.expect("a town")).expect("JSON");
        City::load(town["save"].to_string().as_bytes()).expect("a good save")
    }

    #[test]
    fn a_city_that_stays_the_same_needs_nothing_new() {
        let mut city = town();
        let mut view = View::new(&city);
        let models = view.models();
        assert!(models > 5 && models < view.shelf.len() / 2, "{models}");
        assert_eq!(view.show(&city), Changes::default());
        for _ in 0..20 {
            let lots: Vec<_> = city.buildings().on_lots().keys().copied().collect();
            city.step().expect("a good tick");
            let is_same = city.buildings().on_lots().keys().eq(&lots);
            assert_eq!(view.show(&city).land, !is_same);
        }
    }

    #[test]
    fn batches_have_triangles_and_the_same_city_the_same_frame() {
        let city = town();
        let (view, again) = (View::new(&city), View::new(&city));
        let (light, size) = (Light::at(15.0), Vec2::new(1280.0, 720.0));
        let frame = view.frame(&light, size);
        assert_eq!(frame, again.frame(&light, size));
        let corners = view.stock.corners.len() as u32;
        for batch in frame.passes.iter().flat_map(|it| &it.batches) {
            let levels = view.stock.models[batch.model].expect("it was made");
            let (from, to) = levels[batch.level];
            assert!(from < to && to <= corners && (to - from).is_multiple_of(3));
        }
        assert!(!frame.passes[SHADOWS].plots.is_empty());
    }

    #[test]
    fn what_is_clicked_is_the_building_that_is_seen() {
        let city = town();
        let mut view = View::new(&city);
        let lots: Vec<_> = city.buildings().on_lots().keys().copied().collect();
        let width = view.land.size().0;
        let mut own = 0;
        for &cell in &lots {
            let at = (cell % width, cell / width);
            let place = on_ground(at.0 as f64, at.1 as f64);
            view.camera = Camera::over(place, 5.0);
            view.camera.tilt_by(1.0);
            let eye = view.camera.eye(&view.land, 1.6);
            let roof = place.extend(view.land.height(place) + 0.1);
            let pointer = eye.project(roof).expect("it is in front");
            own += usize::from(view.pick(pointer, 1.6) == Some(at));
        }
        assert_eq!(own, lots.len());
        view.camera.tilt_by(-3.0);
        assert_eq!(view.pick(Vec2::new(0.0, 1.0), 1.6), None);
    }
}
