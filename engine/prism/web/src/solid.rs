//! The city in 3D, in place of the flat map. Tools, panels and rules are the same for both.

use glam::Vec2;
use js_sys::futures::spawn_local;
use prism_city::city::City;
use prism_game::overlays::View as Layer;
use prism_game::scene::camera::{Camera as FlatCamera, Point};
use prism_game::scene::charts::{Fabric, plan};
use prism_game::scene::daylight::{Daylight, hour};
use prism_game::scene::palette::Colors;
use prism_game::tools::Tool;
use prism_view::camera::Camera;
use prism_view::on_ground;
use prism_view::screen::{LARGEST, Screen};
use prism_view::sun::Light;
use prism_view::view::{Marks, View};
use web_sys::{Element, HtmlCanvasElement};

use crate::app::{App, Shared};
use crate::hud::Mood;
use crate::map::Cell;
use crate::page;

/// The light for players who want it to be always day, and for layers.
const ALWAYS_DAY_HOUR: f32 = 13.0;
/// Denser pictures gain little and cost a lot.
const DENSEST: f64 = 1.5;
const FLIGHT_MS: f64 = 350.0;
/// How many pixels of the flat map a cell is high, about, as both start with the same view.
const CELL_PIXELS: f64 = 38.4;
/// From where one can see who walks and drives.
const NEAR: f32 = 7.0;
/// How far the view turns and tilts when the pointer crosses half of it.
const TURN: f32 = 2.4;
const TILT: f32 = 1.6;
const START_TEXT: &str =
    "Drag with the middle button, or with Shift and the right button, to turn and tilt.";
const BUTTON: &str = r#"[data-do="solid"]"#;

pub struct Solid {
    view: View,
    screen: Screen,
    canvas: HtmlCanvasElement,
    flight: Option<Flight>,
    /// The tick and the edit that the view shows.
    shown: Option<(u64, u64)>,
    marks: OwnMarks,
    /// The layer that lies over the city, and the tick and the edit that it shows.
    layer: (OwnLayer, Option<(u64, u64)>),
    /// How long waves and clouds have moved.
    seconds: f32,
    last_ms: f64,
    drawn: Option<(Camera, f32, f32, f64)>,
    /// Where this camera and the one of the flat map were when 3D was left.
    left: Option<(Camera, FlatCamera)>,
}

struct Flight {
    from: Camera,
    to: Camera,
    started_ms: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct OwnLayer {
    view: Option<Layer>,
    colors: Colors,
    /// The parcel to show the edge of.
    parcel: Option<(String, Fabric)>,
    /// Also without a parcel, the division of land is a layer.
    is_on: bool,
    is_always_day: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct OwnMarks {
    path: Vec<Cell>,
    selected: Option<Cell>,
    pointed: Option<Cell>,
    has_grid: bool,
}

impl OwnMarks {
    fn lent(&self) -> Marks<'_> {
        Marks {
            path: &self.path,
            selected: self.selected,
            pointed: self.pointed,
            has_grid: self.has_grid,
        }
    }
}

impl Solid {
    fn follow(&mut self, city: &City, edits: u64, marks: OwnMarks) {
        let now = Some((city.tick, edits));
        let mut is_new = false;
        if self.shown != now {
            let changes = self.view.show(city, marks.lent());
            self.screen.painter.load(&self.view, changes);
            self.shown = now;
            is_new = true;
        } else if self.marks != marks {
            is_new = self.view.mark(city, marks.lent());
            self.screen.painter.load_cells(&self.view);
            // The grid is not a part of the cells.
            is_new |= self.marks.has_grid != marks.has_grid;
        }
        self.marks = marks;
        if is_new {
            self.drawn = None;
        }
    }

    fn cover(&mut self, city: &City, edits: u64, layer: OwnLayer) {
        let now = layer.is_on.then_some((city.tick, edits));
        if (&self.layer.0, self.layer.1) == (&layer, now) {
            return;
        }
        let plan = layer.is_on.then(|| {
            let parcel = layer
                .parcel
                .as_ref()
                .and_then(|(id, fabric)| Some((city.parcels().get_parcel(id)?, *fabric)));
            let light = if layer.is_always_day {
                Daylight::NOON
            } else {
                Daylight::at_hour(hour(city.tick))
            };
            plan(city, layer.view, parcel, layer.colors, light)
        });
        if self.view.lay_over(plan) {
            self.screen.painter.load_overlay(&self.view);
            self.drawn = None;
        }
        self.layer = (layer, now);
    }

    fn fly(&mut self, to: Camera, started_ms: Option<f64>) {
        self.flight = None;
        match started_ms {
            Some(started_ms) => {
                let from = self.view.camera;
                self.flight = Some(Flight {
                    from,
                    to,
                    started_ms,
                });
            }
            None => self.view.camera = to,
        }
    }

    /// Goes on with a flight.
    fn advance(&mut self, time: f64, is_still: bool) {
        let Some(flight) = &self.flight else { return };
        let share = if is_still {
            1.0
        } else {
            ((time - flight.started_ms) / FLIGHT_MS) as f32
        };
        self.view.camera = flight.from.toward(flight.to, share);
        if share >= 1.0 {
            self.flight = None;
        }
    }

    fn goal(&self) -> Camera {
        self.flight.as_ref().map_or(self.view.camera, |it| it.to)
    }
}

/// The zoom at which the flat map shows things as large as a camera in 3D.
fn flat_zoom(middle: Point, distance: f32) -> f64 {
    middle.y * 2.0 / (CELL_PIXELS * f64::from(distance))
}

/// Changes between the flat map and 3D.
pub fn toggle(app: &Shared) {
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    if state.wants_solid {
        state.leave_solid();
        return;
    }
    state.wants_solid = true;
    state.show_solid_button();
    if state.solid.is_some() || state.is_solid_starting {
        return;
    }
    let Some(canvas) = page::find::<HtmlCanvasElement>("#solid") else {
        return;
    };
    state.is_solid_starting = true;
    state.say("Building the city in 3D…", Mood::Good);
    drop(state);
    let app = app.clone();
    spawn_local(async move {
        let screen = Screen::start(canvas.clone()).await;
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        state.is_solid_starting = false;
        match screen {
            Ok(mut screen) => {
                let view = View::new(&state.city);
                screen.painter.open(&view);
                state.solid = Some(Solid {
                    view,
                    screen,
                    canvas,
                    flight: None,
                    shown: None,
                    marks: OwnMarks::default(),
                    layer: Default::default(),
                    seconds: 0.0,
                    last_ms: 0.0,
                    drawn: None,
                    left: None,
                });
                if state.wants_solid {
                    state.say(START_TEXT, Mood::Good);
                }
            }
            Err(error) => {
                web_sys::console::warn_1(&error.into());
                state.leave_solid();
                let text = "3D needs WebGPU, which this browser or graphics card does not offer. The flat map works without it.";
                state.say(text, Mood::Bad);
            }
        }
    });
}

impl App {
    fn leave_solid(&mut self) {
        self.wants_solid = false;
        self.show_solid_button();
    }

    fn show_solid_button(&self) {
        if let Some(button) = page::find::<Element>(BUTTON) {
            page::set_class(&button, "active", self.wants_solid);
            page::set_attribute(&button, "aria-pressed", &self.wants_solid.to_string());
        }
    }

    /// The city in 3D, while the page shows it.
    pub fn in_solid(&mut self) -> Option<&mut Solid> {
        self.solid.as_mut().filter(|_| self.is_solid)
    }

    /// Changes to what the player wants to see.
    pub fn choose_map(&mut self) {
        if self.solid.as_ref().is_some_and(|it| it.screen.is_lost()) {
            if self.is_solid {
                self.look_from_solid();
            }
            self.solid = None;
            self.leave_solid();
            let text = "The graphics card stopped, as it does when its driver is updated. Press 3D to start it again.";
            self.say(text, Mood::Bad);
        }
        let is_solid = self.wants_solid && self.solid.is_some();
        if is_solid == self.is_solid {
            return;
        }
        self.cancel_gesture();
        self.unmark();
        self.pointed = None;
        if is_solid {
            self.look_from_flat();
        } else if self.solid.is_some() {
            self.look_from_solid();
        }
        self.is_solid = is_solid;
        self.followed = None;
        self.needs_frame = true;
        page::set_hidden("#solid", !is_solid);
        page::set_hidden("[data-hint=solid]", !is_solid);
    }

    /// Both maps show the same place from the same side, about as large.
    fn look_from_flat(&mut self) {
        let camera = &self.show.camera;
        let (middle, lay) = (self.middle(), self.lay());
        let (turn, zoom) = (camera.turn(), camera.zoom());
        let cell = camera.cell_at(middle, lay);
        let marks = self.marks();
        let Some(solid) = &mut self.solid else { return };
        solid.follow(&self.city, self.edits, marks);
        solid.flight = None;
        let land = &solid.view.land;
        let mut to = solid.view.camera;
        if let Some((last, flat)) = solid.left.take()
            && flat == self.show.camera
        {
            // Nearer or farther than the flat map can go, too.
            to = last;
            to.look_at(last.focus(), land);
            to.go_to(last.distance(), land);
            solid.view.camera = to;
            return;
        }
        if let Some((x, y)) = cell {
            to.look_at(on_ground(x as f64, y as f64), land);
        }
        // A view that was turned a little by hand stays as it is.
        if to.quarter() != turn {
            to.turn_to(turn);
        }
        to.go_to((middle.y * 2.0 / (CELL_PIXELS * zoom)) as f32, land);
        solid.view.camera = to;
    }

    fn look_from_solid(&mut self) {
        let Some(solid) = &self.solid else { return };
        let to = solid.goal();
        let focus = to.focus();
        let (middle, at) = (self.middle(), self.show.camera);
        for _ in 0..(to.quarter() + 4 - at.turn()) % 4 {
            self.show.rotate(true, middle);
        }
        let zoom = flat_zoom(middle, to.distance());
        self.show.camera.zoom_by(zoom / at.zoom(), middle);
        let target = Point::new(f64::from(focus.x), f64::from(-focus.y));
        let lay = self.lay();
        self.show.camera.focus_on(target, lay, middle, None);
        let flat = self.show.camera;
        if let Some(solid) = &mut self.solid {
            solid.left = Some((to, flat));
        }
    }

    fn marks(&self) -> OwnMarks {
        let builds = self.tool.tool != Tool::Inspect;
        // The camera and the city may move under a pointer that rests.
        let pointed = self
            .pointed
            .filter(|_| builds && self.gesture.is_none() && self.marked.is_none());
        let mut path = self.path.clone();
        if path.is_empty() {
            path = self.show.tracked_cells(&self.city);
        }
        OwnMarks {
            path,
            selected: self.selected,
            pointed: pointed.and_then(|it| self.solid_cell(it)),
            has_grid: builds,
        }
    }

    /// Draws the city in 3D, if anything looks different.
    pub fn draw_solid(&mut self, time: f64, (width, height): (f64, f64)) {
        let is_still = self.is_still();
        if let Some(solid) = &mut self.solid {
            solid.advance(time, is_still);
        }
        let marks = self.marks();
        let has_view = self.view.is_some() || self.fabric.is_some();
        let layer = OwnLayer {
            view: self.view,
            colors: self.colors,
            parcel: self.parcel.clone().zip(self.fabric),
            is_on: has_view || self.city.flood().is_some(),
            is_always_day: self.is_always_day || has_view,
        };
        let hour = if layer.is_always_day {
            ALWAYS_DAY_HOUR
        } else {
            hour(self.city.tick) as f32
        };
        // Vehicles are as far as the time until the next tick.
        let share = if is_still { 1.0 } else { self.pace.share() };
        let moves = self.city.speed() > 0.0 && !is_still;
        let Some(solid) = &mut self.solid else { return };
        let passed = (time - solid.last_ms).clamp(0.0, 100.0);
        solid.last_ms = time;
        if moves {
            solid.seconds += (passed / 1000.0) as f32;
        }
        solid.follow(&self.city, self.edits, marks);
        solid.cover(&self.city, self.edits, layer);
        let density = page::window().device_pixel_ratio().clamp(1.0, DENSEST);
        let density = density.min(f64::from(LARGEST) / width.max(height));
        let size = [width, height].map(|it| (it * density).round().max(1.0) as u32);
        if solid.screen.size() != (size[0], size[1]) {
            solid.canvas.set_width(size[0]);
            solid.canvas.set_height(size[1]);
            solid.screen.resize(size[0], size[1]);
            solid.drawn = None;
        }
        let now = Some((solid.view.camera, hour, solid.seconds, share));
        if solid.drawn == now && !self.needs_frame {
            return;
        }
        solid.view.drive(share);
        let light = Light::at(hour);
        if solid
            .screen
            .draw(&solid.view, &light, solid.seconds)
            .is_some()
        {
            solid.drawn = now;
            self.needs_frame = false;
            self.frames += 1;
        }
    }

    /// Where a point of the map is in the picture, from -1 on the left and at the bottom to 1.
    fn in_picture(&self, at: Point) -> Vec2 {
        let middle = self.middle();
        Vec2::new(
            (at.x / middle.x - 1.0) as f32,
            (1.0 - at.y / middle.y) as f32,
        )
    }

    /// The cell at a point of the map. Tools for things that stand there also find it by them,
    /// and others look for the ground.
    pub fn solid_cell(&self, at: Point) -> Option<Cell> {
        let solid = self.solid.as_ref()?;
        let (at, aspect) = (self.in_picture(at), solid.screen.aspect());
        if matches!(self.tool.tool, Tool::Inspect | Tool::Bulldoze) {
            solid.view.pick(at, aspect)
        } else {
            solid.view.ground_at(at, aspect)
        }
    }

    /// The middle of a cell on the map, for tests.
    pub fn solid_point(&self, (x, y): Cell) -> Option<Point> {
        let solid = self.solid.as_ref()?;
        let at = solid.view.find(x as f64, y as f64, solid.screen.aspect())?;
        let middle = self.middle();
        Some(Point::new(
            f64::from(at.x + 1.0) * middle.x,
            f64::from(1.0 - at.y) * middle.y,
        ))
    }

    pub fn solid_camera(&self) -> Option<Camera> {
        let solid = self.solid.as_ref().filter(|_| self.is_solid);
        solid.map(Solid::camera)
    }

    /// The zoom at which the flat map is about as near as the city in 3D, while that shows.
    pub fn solid_nearness(&self) -> Option<f64> {
        let camera = self.solid_camera()?;
        Some(flat_zoom(self.middle(), camera.distance()))
    }

    /// Finds where places are in the picture, from -1 on the left and at the top to 1.
    pub fn solid_finder(&self) -> Option<impl Fn(Point) -> Option<(f64, f64)>> {
        let solid = self.solid.as_ref().filter(|_| self.is_solid)?;
        let find = solid.view.finder(solid.screen.aspect());
        Some(move |at: Point| {
            let at = find(at.x, at.y)?;
            Some((f64::from(at.x), f64::from(-at.y)))
        })
    }

    /// Finds where the label of a cell goes, and how wide the cell is there.
    pub fn solid_labels(&self, middle: Point) -> Option<impl Fn(Cell) -> Option<(Point, f64)>> {
        let solid = self.solid.as_ref().filter(|_| self.is_solid)?;
        let find = solid.view.finder(solid.screen.aspect());
        let find = move |x: f64, y: f64| {
            let at = find(x, y)?;
            let (x, y) = (f64::from(at.x + 1.0), f64::from(1.0 - at.y));
            Some(Point::new(x * middle.x, y * middle.y))
        };
        Some(move |(x, y): Cell| {
            let (x, y) = (x as f64, y as f64);
            let at = find(x, y)?;
            let wide = [find(x + 0.5, y)? - at, find(x, y + 0.5)? - at];
            let wide = wide.map(|it| it.x.abs() * 2.0);
            Some((at, wide[0] + wide[1]))
        })
    }

    pub fn solid_look_at(&mut self, (x, y): Cell, started_ms: Option<f64>) {
        let marks = self.marks();
        let Some(solid) = &mut self.solid else { return };
        // The city may be another one now.
        solid.follow(&self.city, self.edits, marks);
        let mut to = solid.goal();
        to.look_at(on_ground(x as f64, y as f64), &solid.view.land);
        solid.fly(to, started_ms);
    }

    pub fn solid_drag(&mut self, from: Point, to: Point) {
        let (from, to) = (self.in_picture(from), self.in_picture(to));
        let Some(solid) = &mut self.solid else { return };
        solid.flight = None;
        let aspect = solid.screen.aspect();
        solid.view.camera.drag(from, to, aspect, &solid.view.land);
    }

    pub fn solid_turn_by(&mut self, from: Point, to: Point) {
        let by = self.in_picture(from) - self.in_picture(to);
        let Some(solid) = &mut self.solid else { return };
        solid.flight = None;
        solid.view.camera.turn_by(by.x * TURN);
        solid.view.camera.tilt_by(by.y * TILT);
    }

    pub fn solid_zoom(&mut self, factor: f64, at: Point) {
        let at = self.in_picture(at);
        let Some(solid) = &mut self.solid else { return };
        solid.flight = None;
        let (aspect, land) = (solid.screen.aspect(), &solid.view.land);
        solid
            .view
            .camera
            .zoom((1.0 / factor) as f32, at, aspect, land);
    }

    /// Turns by a quarter, and to one of the four sides if it was between them.
    pub fn solid_quarter(&mut self, is_clockwise: bool, started_ms: Option<f64>) {
        let Some(solid) = &mut self.solid else { return };
        let mut to = solid.goal();
        to.turn_to(to.quarter() + if is_clockwise { 1 } else { 3 });
        solid.fly(to, started_ms);
    }
}

impl Solid {
    /// Where the camera is and what stands, for tests.
    pub fn numbers(&self) -> serde_json::Value {
        let camera = self.view.camera;
        let focus = camera.focus();
        let (things, moving) = self.view.counts();
        serde_json::json!({
            "focus": [focus.x, -focus.y],
            "distance": camera.distance(),
            "turn": camera.turn(),
            "tilt": camera.tilt(),
            "pointed": self.marks.pointed.map(|(x, y)| [x, y]),
            "isFlying": self.flight.is_some(),
            "things": things,
            "moving": moving,
            "poseBuilds": self.view.pose_builds(),
            "vehicles": self.view.vehicles().map(|(name, at)| (name, [at.x, -at.y])).collect::<std::collections::BTreeMap<_, _>>(),
            "layerCells": self.view.overlay.cells.chunks(4).filter(|it| it[3] > 0).count(),
            "layerCorners": self.view.overlay.count(),
        })
    }

    pub fn camera(&self) -> Camera {
        self.view.camera
    }

    pub fn quarter(&self) -> usize {
        self.goal().quarter()
    }

    pub fn stop(&mut self) {
        self.flight = None;
    }

    pub fn go(&mut self, right: f32, ahead: f32) {
        self.flight = None;
        self.view.camera.go(right, ahead, &self.view.land);
    }

    pub fn tilt(&mut self, by: f32) {
        self.flight = None;
        self.view.camera.tilt_by(by);
    }

    /// Goes near enough to see who walks and drives.
    pub fn come_near(&mut self) {
        let distance = self.view.camera.distance().min(NEAR);
        self.view.camera.go_to(distance, &self.view.land);
    }
}
