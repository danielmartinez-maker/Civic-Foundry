//! All that is shown of a city, kept from one picture to the next.

use std::rc::Rc;

use glam::{Vec2, Vec3};
use prism_city::city::City;
use prism_city::zones::{ZoneKind, Zoning};
use prism_game::scene::art::Catalog;
use prism_game::scene::charts::Plan;
use prism_models::{LEVELS, Shelf};

use crate::camera::Camera;
use crate::grass::Pads;
use crate::land::Land;
use crate::lists::{Batch, Crowd, Look, Plot, Sight, Size, choose, plots};
use crate::on_ground;
use crate::overlay::Overlay;
use crate::stage::{Thing, standing};
use crate::sun::{Light, SHADOWS};
use crate::traffic::Traffic;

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

/// What a player does with the city.
#[derive(Clone, Copy, Debug, Default)]
pub struct Marks<'a> {
    /// The columns and rows that a tool goes over.
    pub path: &'a [(usize, usize)],
    pub selected: Option<(usize, usize)>,
    /// What the pointer is over.
    pub pointed: Option<(usize, usize)>,
    /// Shows where one cell ends and the next begins.
    pub has_grid: bool,
}

/// These say more than the cover of a cell, which has the lowest three bits.
const ZONE: u8 = 1 << 3;
const PATH: u8 = 1 << 5;
const SELECTED: u8 = 1 << 6;
const POINTED: u8 = 1 << 7;

/// What a graphics card has to get anew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub models: bool,
    pub land: bool,
    pub cells: bool,
    pub overlay: bool,
    pub beyond: bool,
}

pub struct View {
    art: Catalog,
    shelf: Shelf,
    pub stock: Stock,
    sizes: Vec<Size>,
    pub land: Land,
    pub plots: Vec<Plot>,
    /// What covers and marks each cell, for the shader.
    pub cells: Vec<u8>,
    pub has_grid: bool,
    plan: Option<Plan>,
    pub overlay: Overlay,
    standing: Crowd,
    /// The trees around the map, and the streets that they make room for.
    trees: Crowd,
    exits: Vec<((i32, i32), (i32, i32))>,
    /// Where things on meadows leave no room for grass.
    pub pads: Pads,
    traffic: Traffic,
    /// The vehicles where they are now.
    moving: Vec<Thing>,
    pose_builds: usize,
    pose_share: Option<f64>,
    pub camera: Camera,
}

/// What each picture and each map of shadows shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pass {
    pub batches: Vec<Batch>,
    /// Plots and their versions.
    pub plots: Vec<(usize, usize)>,
    /// The same beyond the map.
    pub beyond: Vec<(usize, usize)>,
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
            cells: Vec::new(),
            has_grid: false,
            plan: None,
            overlay: Overlay::default(),
            standing: Crowd::default(),
            trees: Crowd::default(),
            exits: Vec::new(),
            pads: Pads::new(),
            traffic: Traffic::default(),
            moving: Vec::new(),
            pose_builds: 0,
            pose_share: None,
            camera: Camera::over(Vec2::ZERO, 1.0),
            art,
            shelf,
            land,
        };
        view.show(city, Marks::default());
        view.plant();
        view.lay_out();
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
    pub fn show(&mut self, city: &City, marks: Marks) -> Changes {
        let mut changes = Changes::default();
        if let Some(land) = self.land.renewed(city, EXAGGERATION) {
            changes.beyond = !Rc::ptr_eq(&land.beyond, &self.land.beyond);
            self.plots = plots(&land);
            self.land = land;
            if changes.beyond || self.exits != self.land.exits() {
                changes.models |= self.plant();
            }
            changes.land = true;
            // What lay on the old land comes again with the next plan.
            self.plan = None;
            self.overlay = Overlay::default();
            self.lay_out();
            changes.overlay = true;
        }
        changes.cells = self.mark(city, marks);
        let things = standing(city, &self.art, &self.shelf, &self.land);
        self.traffic
            .follow(city, &self.art, &self.shelf, &self.land);
        // The vehicles, their journeys or the ground may have changed even at the same tick.
        self.pose_share = None;
        self.drive(1.0);
        for at in 0..things.len() + self.moving.len() {
            let thing = things
                .get(at)
                .unwrap_or_else(|| &self.moving[at - things.len()]);
            changes.models |= self.stock.need(&self.shelf, &mut self.sizes, thing.model);
        }
        self.pads = self.pads_of(&things);
        self.standing = Crowd::new(things, &self.sizes);
        changes
    }

    fn pads_of(&self, things: &[Thing]) -> Pads {
        let things = things.iter().filter(|it| !self.shelf.grows(it.model));
        let mut pads = Pads::new();
        for it in things {
            let Some((x, y)) = self.land.cell_at(it.at.truncate()) else {
                continue;
            };
            // From the middle to a corner of its square floor.
            let half = self.sizes[it.model].radius * it.size / std::f32::consts::SQRT_2;
            let pad = pads.entry((x as i32, y as i32)).or_default();
            if half > pad[2] {
                *pad = [it.at.x, it.at.y, half];
            }
        }
        pads
    }

    /// Lets trees grow around the map, but not on streets that leave it. Returns whether that
    /// needs new models.
    fn plant(&mut self) -> bool {
        self.exits = self.land.exits();
        let mut trees = self.land.beyond.trees(&self.art, &self.shelf);
        trees.retain(|tree| {
            let (x, y) = (tree.at.x.round() as i32, -tree.at.y.round() as i32);
            let is_on = |&((column, row), (dx, dy)): &((i32, i32), (i32, i32))| {
                let (ahead, down) = (x - column, y - row);
                ahead * dy == down * dx && ahead * dx + down * dy > 0
            };
            !self.exits.iter().any(is_on)
        });
        let mut is_new = false;
        for tree in &trees {
            is_new |= self.stock.need(&self.shelf, &mut self.sizes, tree.model);
        }
        self.trees = Crowd::new(trees, &self.sizes);
        is_new
    }

    /// Puts vehicles where they are after a share of the last tick.
    pub fn drive(&mut self, share: f64) {
        if self.pose_share == Some(share) {
            return;
        }
        self.pose_builds += 1;
        self.moving = self.traffic.now(share, &self.land);
        self.pose_share = Some(share);
    }

    /// Actual interpolations performed, for diagnostics and regression tests.
    pub fn pose_builds(&self) -> usize {
        self.pose_builds
    }

    /// The names and places of all vehicles.
    pub fn vehicles(&self) -> impl Iterator<Item = (&str, Vec3)> {
        self.traffic.names().zip(self.moving.iter().map(|it| it.at))
    }

    /// Lays what a layer shows over the city. Returns whether it looks different.
    pub fn lay_over(&mut self, plan: Option<Plan>) -> bool {
        let is_new = plan != self.plan;
        if is_new {
            self.plan = plan;
            self.lay_out();
        }
        is_new
    }

    fn lay_out(&mut self) {
        let none = Plan::default();
        let plan = self.plan.as_ref().unwrap_or(&none);
        self.overlay = self.overlay.renewed(plan, &self.land);
    }

    /// Follows what the player does. Returns whether any cell looks different.
    pub fn mark(&mut self, city: &City, marks: Marks) -> bool {
        self.has_grid = marks.has_grid;
        let zones = city
            .zones()
            .cells()
            .iter()
            .map(|it| match it.map(Zoning::kind) {
                None => 0,
                Some(ZoneKind::Residential) => ZONE,
                Some(ZoneKind::Commercial) => 2 * ZONE,
                Some(ZoneKind::Industrial) => 3 * ZONE,
            });
        let covers = self.land.covers().iter();
        let mut cells: Vec<_> = covers
            .zip(zones)
            .map(|(&it, zone)| it as u8 | zone)
            .collect();
        let (width, height) = self.land.size();
        let path = marks.path.iter().map(|&it| (it, PATH));
        let others = [(marks.selected, SELECTED), (marks.pointed, POINTED)];
        let others = others
            .into_iter()
            .filter_map(|(at, mark)| Some((at?, mark)));
        for ((x, y), mark) in path.chain(others) {
            if x < width && y < height {
                cells[y * width + x] |= mark;
            }
        }
        let is_new = cells != self.cells;
        self.cells = cells;
        is_new
    }

    /// The column and row of the ground at a place in the picture, also behind a building.
    pub fn ground_at(&self, pointer: Vec2, aspect: f32) -> Option<(usize, usize)> {
        let eye = self.camera.eye(&self.land, aspect);
        let place = self.land.hit(eye.at, eye.ray(pointer))?;
        self.land.cell_at(place.truncate())
    }

    /// Finds where columns and rows are in the picture. Nothing behind the camera.
    pub fn finder(&self, aspect: f32) -> impl Fn(f64, f64) -> Option<Vec2> + '_ {
        let eye = self.camera.eye(&self.land, aspect);
        move |column, row| {
            let at = on_ground(column, row);
            eye.project(at.extend(self.land.top(at)))
        }
    }

    /// Where the middle of a cell is in the picture.
    pub fn find(&self, column: f64, row: f64, aspect: f32) -> Option<Vec2> {
        self.finder(aspect)(column, row)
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
            // In the widest map of shadows, those of trees are a few pixels large.
            let none = Crowd::default();
            let trees = if at == SHADOWS - 1 {
                &none
            } else {
                &self.trees
            };
            pass.batches = choose(
                [&self.standing, trees],
                &self.moving,
                look,
                &self.sizes,
                &mut frame.things,
            );
            // Where coarser ground is higher than the one that is seen, it would shade it.
            let look = Look { simpler: 0, ..look };
            let seen = |plots: &[Plot]| {
                let plots = plots.iter().enumerate();
                let plots = plots.filter(|(_, it)| look.sight.sees(it.low, it.high));
                plots.map(|(at, it)| (at, it.level(&look))).collect()
            };
            pass.plots = seen(&self.plots);
            pass.beyond = seen(&self.land.beyond.plots);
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
    fn unchanged_share_reuses_vehicle_poses_until_the_city_changes() {
        let row = include_str!("../../game/tests/saves/towns.jsonl")
            .lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("JSON"))
            .find(|row| row["name"] == "transit 1")
            .expect("traffic fixture");
        let mut city = City::load(row["save"].to_string().as_bytes()).expect("city");
        for _ in 0..10 {
            city.step().expect("tick");
        }
        let mut view = View::new(&city);
        assert!(view.vehicles().count() > 0, "a populated traffic fixture");
        view.drive(1.0);
        let before = view.pose_builds;
        let places = view.moving.clone();
        for _ in 0..100 {
            view.drive(1.0);
        }
        assert_eq!(view.pose_builds, before, "paused poses must not be rebuilt");
        assert_eq!(view.moving, places);
        view.drive(0.5);
        assert_eq!(view.pose_builds, before + 1);
        assert_eq!(view.moving, view.traffic.now(0.5, &view.land));
        view.drive(1.0);
        city.step().expect("next tick");
        view.show(&city, Marks::default());
        assert_eq!(
            view.pose_builds,
            before + 3,
            "the same share after a new tick must rebuild"
        );
        assert_eq!(view.moving, view.traffic.now(1.0, &view.land));
        view.show(&city, Marks::default());
        assert_eq!(
            view.pose_builds,
            before + 4,
            "same-tick edits and city replacement must invalidate"
        );
    }

    #[test]
    fn a_city_that_stays_the_same_needs_nothing_new() {
        let mut city = town();
        let mut view = View::new(&city);
        let models = view.models();
        assert!(models > 5 && models < view.shelf.len() / 2, "{models}");
        assert_eq!(view.show(&city, Marks::default()), Changes::default());
        for _ in 0..20 {
            let lots: Vec<_> = city.buildings().on_lots().keys().copied().collect();
            city.step().expect("a good tick");
            let is_same = city.buildings().on_lots().keys().eq(&lots);
            assert_eq!(view.show(&city, Marks::default()).land, !is_same);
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
    fn the_ground_that_casts_shadows_is_the_ground_one_sees() {
        // Coarser ground would shade the banks of rivers.
        let mut view = View::new(&City::mountain_valley().ok().expect("the valley"));
        for distance in [3.0, 12.0, 60.0] {
            view.camera = Camera::over(on_ground(40.0, 40.0), distance);
            let frame = view.frame(&Light::at(15.0), Vec2::new(1280.0, 720.0));
            let [near @ .., seen] = &frame.passes;
            for pass in near {
                for (cast, seen) in [(&pass.plots, &seen.plots), (&pass.beyond, &seen.beyond)] {
                    for (plot, level) in cast {
                        let same = seen.iter().find(|it| it.0 == *plot);
                        assert!(same.is_none_or(|it| it.1 == *level));
                    }
                }
            }
        }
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

    #[test]
    fn marks_come_and_go_without_a_change_of_the_land() {
        let city = town();
        let mut view = View::new(&city);
        let (width, plain) = (view.land.size().0, view.cells.clone());
        let marks = Marks {
            path: &[(1, 1), (2, 1), (999, 999)],
            selected: Some((2, 1)),
            pointed: Some((3, 2)),
            has_grid: true,
        };
        let changes = view.show(&city, marks);
        let cells = Changes {
            cells: true,
            ..Changes::default()
        };
        assert_eq!(changes, cells);
        assert!(view.has_grid);
        for (cell, (now, before)) in view.cells.iter().zip(&plain).enumerate() {
            let mark = match (cell % width, cell / width) {
                (1, 1) => PATH,
                (2, 1) => PATH | SELECTED,
                (3, 2) => POINTED,
                _ => 0,
            };
            assert_eq!(*now, before | mark);
            assert_eq!(now & 7, view.land.covers()[cell] as u8);
            let zone = [
                None,
                Some(ZoneKind::Residential),
                Some(ZoneKind::Commercial),
                Some(ZoneKind::Industrial),
            ][usize::from(now >> 3 & 3)];
            assert_eq!(city.zones().cells()[cell].map(Zoning::kind), zone);
        }
        assert!(!view.mark(&city, marks));
        assert!(view.mark(&city, Marks::default()));
        assert_eq!(view.cells, plain);
    }

    #[test]
    fn roads_go_where_the_ground_is_and_not_where_a_roof_is() {
        let city = town();
        let mut view = View::new(&city);
        view.camera.tilt_by(-1.0);
        let eye = view.camera.eye(&view.land, 1.6);
        let (mut same, mut behind) = (0, 0);
        for step in 0..400 {
            let at = Vec2::new(
                f64::from(step % 20) as f32 / 10.0 - 1.0,
                (step / 20) as f32 / 10.0 - 1.0,
            );
            let ground = view.ground_at(at, 1.6);
            let hit = view.land.hit(eye.at, eye.ray(at));
            assert_eq!(ground, hit.and_then(|it| view.land.cell_at(it.truncate())));
            if view.pick(at, 1.6) == ground {
                same += 1;
            } else {
                behind += 1;
            }
        }
        assert!(same > 100 && behind > 0, "{same} {behind}");
    }

    #[test]
    fn things_on_meadows_have_pads_without_grass() {
        let view = View::new(&City::starter().map_err(|it| it.0).expect("a city"));
        let (width, _) = view.land.size();
        let on_grass = view.pads.iter().filter(|((x, y), _)| {
            let cover = view.land.covers()[*y as usize * width + *x as usize];
            cover < crate::land::Cover::Rock
        });
        let sizes: Vec<_> = on_grass.map(|(_, pad)| pad[2]).collect();
        assert!(sizes.len() > 3, "{}", sizes.len());
        assert!(sizes.iter().all(|it| (0.01..0.5).contains(it)), "{sizes:?}");
    }

    #[test]
    fn water_is_found_where_it_is_seen() {
        let city = City::mountain_valley().map_err(|it| it.0).expect("a map");
        let mut view = View::new(&city);
        view.camera.tilt_by(-0.3);
        let covers = view.land.covers();
        let (width, height) = view.land.size();
        let is_water = |x: usize, y: usize| covers[y * width + x] == crate::land::Cover::Water;
        let cells = (1..height - 1).flat_map(|y| (1..width - 1).map(move |x| (x, y)));
        let wide: Vec<_> = cells.filter(|&(x, y)| is_water(x, y)).step_by(3).collect();
        assert!(wide.len() > 10, "{}", wide.len());
        for (x, y) in wide {
            view.camera
                .look_at(on_ground(x as f64, y as f64), &view.land);
            let at = view.find(x as f64, y as f64, 1.6).expect("in front");
            assert_eq!(view.ground_at(at, 1.6), Some((x, y)));
            let place = on_ground(x as f64, y as f64);
            assert!(view.land.top(place) > view.land.height(place) + 0.05);
        }
    }

    #[test]
    fn parks_stand_on_level_ground_and_are_found() {
        let names = ["pocket-park", "playground", "court"];
        for (kind, name) in prism_city::parks::PARKS.into_iter().zip(names) {
            let mut city = City::starter().map_err(|it| it.0).expect("a city");
            let mut view = View::new(&city);
            let (width, height) = view.land.size();
            let mut cells = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
            let place =
                |&(x, y): &(usize, usize)| city.place_park(kind, x as f64, y as f64).is_ok();
            let (x, y) = cells.find(place).expect("a place beside a road");
            assert!(view.show(&city, Marks::default()).land);
            assert_eq!(view.land.covers()[y * width + x], crate::land::Cover::Lot);
            let things = view.standing.things();
            let middle = on_ground(x as f64, y as f64);
            let is_here = |it: &&Thing| {
                view.shelf.name(it.model).contains(name)
                    && (it.at.truncate() - middle).length() < 0.5
            };
            assert!(things.iter().any(|it| is_here(&it)), "{kind:?}");
        }
    }
}
