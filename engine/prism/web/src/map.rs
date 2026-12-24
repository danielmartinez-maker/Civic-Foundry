//! What players do on the map with the mouse and the keyboard.

use prism_game::scene::camera::Point;
use prism_game::tools::{self, TOOLS, Tool, ToolSpec};
use web_sys::{Element, HtmlElement, KeyboardEvent, PointerEvent, WheelEvent};

use crate::app::App;
use crate::hud::Mood;
use crate::page;

pub type Cell = (usize, usize);

const ZOOM_IN: f64 = 1.12;
const ZOOM_OUT: f64 = 0.89;
/// How far an arrow key moves the map, in pixels.
const KEY_STEP: f64 = 28.0;
/// The same in 3D, as a share of the distance.
const SOLID_STEP: f32 = 0.08;
const TILT_STEP: f32 = 0.1;
/// What has its own use for keys while it has the focus.
const CONTROLS: &str =
    r#"button, input, select, textarea, [contenteditable="true"], [role="textbox"]"#;
const FIELDS: &str = r#"input, select, textarea, [contenteditable="true"], [role="textbox"]"#;

/// Something that takes longer than a click.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    Move {
        pointer: i32,
        from: Point,
        /// Turns and tilts the view in 3D instead.
        is_turn: bool,
    },
    Road {
        pointer: i32,
        start: Cell,
    },
    Zone {
        /// `None` for the keyboard.
        pointer: Option<i32>,
        start: Cell,
        end: Cell,
    },
}

impl Gesture {
    fn pointer(self) -> Option<i32> {
        match self {
            Self::Move { pointer, .. } | Self::Road { pointer, .. } => Some(pointer),
            Self::Zone { pointer, .. } => pointer,
        }
    }
}

/// How the page writes about a tool.
fn tool_button(spec: &ToolSpec) -> Option<HtmlElement> {
    page::find(&format!(r#"[data-tool="{}"]"#, spec.id))
}

fn describe_tool(spec: &ToolSpec) {
    let hint = page::find::<Element>(&format!("#tool-help-{}", spec.id));
    let hint = hint.and_then(|it| it.text_content()).unwrap_or_default();
    page::write("[data-tool-name]", spec.label);
    page::write("[data-tool-hint]", &hint);
}

impl App {
    pub fn index(&self, (x, y): Cell) -> usize {
        y * self.city.world.terrain().grid.width + x
    }

    /// A point on the page on the map.
    pub fn on_map(&self, x: i32, y: i32) -> Point {
        let place = self.canvas.get_bounding_client_rect();
        Point::new(f64::from(x) - place.left(), f64::from(y) - place.top())
    }

    fn cell_at(&self, event: &PointerEvent) -> Option<Cell> {
        self.cell_on_map(self.on_map(event.client_x(), event.client_y()))
    }

    pub fn cell_on_map(&self, at: Point) -> Option<Cell> {
        if self.is_solid {
            return self.solid_cell(at);
        }
        self.show.camera.cell_at(at, self.lay())
    }

    /// The middle of the map on the page.
    pub fn middle(&self) -> Point {
        let place = self.canvas.get_bounding_client_rect();
        Point::new(place.width() / 2.0, place.height() / 2.0)
    }

    /// Moves the camera to a cell, at once or in a short flight.
    pub fn look_at(&mut self, (x, y): Cell, is_flight: bool) {
        let start = (is_flight && !self.is_still()).then(crate::app::now);
        if self.is_solid {
            self.solid_look_at((x, y), start);
            return;
        }
        let (lay, middle) = (self.lay(), self.middle());
        let target = Point::new(x as f64, y as f64);
        self.show.camera.focus_on(target, lay, middle, start);
    }

    pub fn look_at_middle(&mut self, is_flight: bool) {
        let grid = &self.city.world.terrain().grid;
        self.look_at((grid.width / 2, grid.height / 2), is_flight);
    }

    pub fn turn_map(&mut self, is_clockwise: bool) {
        if self.is_solid {
            let start = (!self.is_still()).then(crate::app::now);
            self.solid_quarter(is_clockwise, start);
            return;
        }
        let middle = self.middle();
        self.show.rotate(is_clockwise, middle);
    }

    pub fn pick_tool(&mut self, id: &str) {
        let Some(spec) = TOOLS.iter().find(|it| it.id == id) else {
            return;
        };
        self.cancel_gesture();
        self.tool_button = None;
        self.tool = spec;
        for button in page::all::<Element>("[data-tool]") {
            let is_active = button.get_attribute("data-tool").as_deref() == Some(id);
            page::set_class(&button, "active", is_active);
            page::set_attribute(&button, "aria-pressed", &is_active.to_string());
        }
        describe_tool(spec);
        let group = tool_button(spec).and_then(|it| it.get_attribute("data-group"));
        let group = group.unwrap_or_default();
        if let Some(dock) = page::find::<Element>(".build-dock") {
            page::set_attribute(&dock, "data-active-group", &group);
        }
        self.show_tool_group(&group);
    }

    /// Lets go of the pointer and of what the player began.
    pub fn cancel_gesture(&mut self) {
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        self.path.clear();
        if let Some(pointer) = gesture.pointer() {
            // Fails if the pointer is gone.
            let _ = self.canvas.release_pointer_capture(pointer);
        }
        if let Gesture::Zone { .. } = gesture {
            describe_tool(self.tool);
        }
    }

    fn preview_zone(&mut self, pointer: Option<i32>, start: Cell, end: Cell) {
        let Tool::Zone(kind) = self.tool.tool else {
            return;
        };
        self.gesture = Some(Gesture::Zone {
            pointer,
            start,
            end,
        });
        let corners = [self.index(start), self.index(end)];
        let (cells, skipped) = tools::zone_area(&self.city, kind, corners);
        let width = self.city.world.terrain().grid.width;
        let count = cells.len();
        let place = |cell| (cell % width, cell / width);
        self.path = cells.into_iter().map(place).collect();
        let name = self.tool.id.trim_start_matches("zone-");
        let size = (start.0.abs_diff(end.0) + 1, start.1.abs_diff(end.1) + 1);
        page::write(
            "[data-tool-name]",
            &format!("{name} {} x {}", size.0, size.1),
        );
        let how = if pointer.is_none() {
            "Enter"
        } else {
            "Release"
        };
        page::write(
            "[data-tool-hint]",
            &format!("{count} to zone, {skipped} skipped. {how} to apply, Esc to cancel."),
        );
    }

    /// Uses the tool from one cell to another.
    fn use_tool(&mut self, start: Cell, end: Cell) {
        let cells = [self.index(start), self.index(end)];
        let result = self.undo.use_tool(&mut self.city, self.tool, cells);
        self.edits += 1;
        self.show_undo();
        let is_done = result.is_ok();
        let is_road = matches!(self.tool.tool, Tool::Road(_));
        if is_done && !is_road {
            self.has_done(self.tool.id);
        }
        self.tell(result);
        // Roads leave the Inspector as it is.
        if !is_road {
            self.selected = Some(end);
            self.show_inspector();
        }
        if is_done && matches!(self.tool.tool, Tool::Stop(_)) {
            self.show_lines(None);
        }
    }

    pub fn inspect(&mut self, cell: Cell) {
        self.selected = Some(cell);
        self.has_done("inspect");
        self.show_inspector();
    }

    pub fn pointer_down(&mut self, event: &PointerEvent) {
        if self.gesture.is_some_and(|it| it.pointer().is_some()) {
            return;
        }
        self.cancel_gesture();
        self.tool_button = None;
        let (pointer, button) = (event.pointer_id(), event.button());
        if (0..=2).contains(&button) {
            self.stop_flight();
        }
        if button == 1 || button == 2 {
            let from = self.on_map(event.client_x(), event.client_y());
            let is_turn = self.is_solid && (button == 1 || event.shift_key());
            self.gesture = Some(Gesture::Move {
                pointer,
                from,
                is_turn,
            });
            let _ = self.canvas.set_pointer_capture(pointer);
            return;
        }
        if button != 0 {
            return;
        }
        let cell = self.cell_at(event);
        self.pick_parcel(cell);
        let Some(cell) = cell else { return };
        match self.tool.tool {
            Tool::Zone(_) => {
                self.preview_zone(Some(pointer), cell, cell);
                let _ = self.canvas.set_pointer_capture(pointer);
            }
            Tool::Road(_) => {
                self.gesture = Some(Gesture::Road {
                    pointer,
                    start: cell,
                });
                self.path = vec![cell];
                let _ = self.canvas.set_pointer_capture(pointer);
            }
            Tool::Inspect => self.inspect(cell),
            _ => self.use_tool(cell, cell),
        }
    }

    pub fn pointer_move(&mut self, event: &PointerEvent) {
        self.point_at(event);
        let own = Some(event.pointer_id());
        match self.gesture.filter(|it| it.pointer() == own) {
            Some(Gesture::Move {
                pointer,
                from,
                is_turn,
            }) => {
                let to = self.on_map(event.client_x(), event.client_y());
                if is_turn {
                    self.solid_turn_by(from, to);
                } else if self.is_solid {
                    self.solid_drag(from, to);
                } else {
                    self.show.camera.move_by(to - from);
                }
                self.gesture = Some(Gesture::Move {
                    pointer,
                    from: to,
                    is_turn,
                });
            }
            Some(Gesture::Zone {
                pointer,
                start,
                end,
            }) => {
                if let Some(cell) = self.cell_at(event).filter(|&it| it != end) {
                    self.preview_zone(pointer, start, cell);
                }
            }
            Some(Gesture::Road { start, .. }) => {
                if let Some(cell) = self.cell_at(event) {
                    let width = self.city.world.terrain().grid.width;
                    let path = tools::path(width, self.index(start), self.index(cell));
                    let place = |cell| (cell % width, cell / width);
                    self.path = path.into_iter().map(place).collect();
                }
            }
            None => {}
        }
    }

    pub fn pointer_left(&mut self, _: &PointerEvent) {
        self.pointed = None;
    }

    /// Stays where the camera is.
    fn stop_flight(&mut self) {
        match self.in_solid() {
            Some(solid) => solid.stop(),
            None => self.show.camera.cancel_focus(),
        }
    }

    /// Goes by steps of a key, to the right and ahead.
    fn step(&mut self, right: f32, ahead: f32) {
        match self.in_solid() {
            Some(solid) => solid.go(right * SOLID_STEP, ahead * SOLID_STEP),
            None => {
                let by = Point::new(f64::from(-right) * KEY_STEP, f64::from(ahead) * KEY_STEP);
                self.show.camera.move_by(by);
            }
        }
    }

    pub fn pointer_up(&mut self, event: &PointerEvent) {
        let own = Some(event.pointer_id());
        let Some(gesture) = self.gesture.filter(|it| it.pointer() == own) else {
            return;
        };
        // The map also hears of releases over the panels, where nobody wants to build.
        let (x, y) = (event.client_x() as f32, event.client_y() as f32);
        let below = page::document().element_from_point(x, y);
        let is_on_map = below.as_ref() == Some(self.canvas.as_ref());
        let cell = self.cell_at(event).filter(|_| is_on_map);
        match gesture {
            Gesture::Move { .. } => self.cancel_gesture(),
            Gesture::Zone { start, .. } => {
                self.cancel_gesture();
                if let Some(cell) = cell {
                    self.use_tool(start, cell);
                }
            }
            Gesture::Road { start, .. } if event.button() == 0 => {
                self.cancel_gesture();
                if let Some(cell) = cell {
                    self.use_tool(start, cell);
                }
            }
            Gesture::Road { .. } => {}
        }
    }

    pub fn pointer_lost(&mut self, event: &PointerEvent) {
        let own = Some(event.pointer_id());
        if self.gesture.is_some_and(|it| it.pointer() == own) {
            self.cancel_gesture();
        }
    }

    pub fn wheel(&mut self, event: &WheelEvent) {
        event.prevent_default();
        let factor = if event.delta_y() < 0.0 {
            ZOOM_IN
        } else {
            ZOOM_OUT
        };
        let at = self.on_map(event.client_x(), event.client_y());
        if self.is_solid {
            self.solid_zoom(factor, at);
        } else {
            self.show.camera.zoom_by(factor, at);
        }
    }

    /// Gives the focus back to the button of the tool that was picked with the keyboard.
    fn leave_map(&mut self) {
        let button = self.tool_button.take();
        let active = page::document().active_element();
        if let Some(button) = button.filter(|_| active.as_ref() == Some(self.canvas.as_ref())) {
            page::focus_on(&button);
        }
    }

    pub fn key_down(&mut self, event: &KeyboardEvent, target: Option<&Element>) {
        let key = event.key();
        let is_command = (event.ctrl_key() || event.meta_key()) && !event.alt_key();
        if is_command && !event.repeat() {
            let edit = match (key.to_ascii_lowercase().as_str(), event.shift_key()) {
                ("z", false) => Some(Self::undo_edit as fn(&mut Self)),
                ("z", true) | ("y", false) => Some(Self::redo_edit as fn(&mut Self)),
                _ => None,
            };
            if let Some(edit) = edit {
                // Fields undo what was typed into them.
                if !target.is_some_and(|it| page::closest::<Element>(it, FIELDS).is_some()) {
                    event.prevent_default();
                    edit(self);
                }
                return;
            }
        }
        if event.alt_key() || event.ctrl_key() || event.meta_key() || event.is_composing() {
            return;
        }
        if key == "Escape" {
            self.stop_flight();
            if !matches!(self.gesture, Some(Gesture::Move { .. })) {
                self.cancel_gesture();
            }
            self.leave_map();
            return;
        }
        if key == "Enter" && target.is_some_and(|it| it.id() == "search") {
            event.prevent_default();
            self.go_to_found(0);
            return;
        }
        let is_typing = target.is_some_and(|it| page::closest::<Element>(it, FIELDS).is_some());
        if key == "/" && !is_typing {
            // The browser would type it into the field.
            event.prevent_default();
            self.leave_coach_for("search");
            self.open_panel(Some("search"));
            return;
        }
        if target.is_some_and(|it| page::closest::<Element>(it, CONTROLS).is_some()) {
            return;
        }
        if self.zone_key(event, &key) {
            event.prevent_default();
            return;
        }
        let mut letters = key.chars();
        if let (Some(letter), None) = (letters.next(), letters.next()) {
            let letter = letter.to_ascii_uppercase();
            if let Some(spec) = TOOLS.iter().find(|it| it.key == letter) {
                self.pick_tool(spec.id);
            }
        }
        match key.as_str() {
            "Home" => {
                event.prevent_default();
                self.look_at_middle(true);
            }
            "q" | "Q" => self.turn_map(false),
            "e" | "E" => self.turn_map(true),
            " " => {
                event.prevent_default();
                let is_paused = self.city.speed() == 0.0;
                self.set_speed(if is_paused { 1.0 } else { 0.0 });
            }
            "ArrowLeft" => self.step(-1.0, 0.0),
            "ArrowRight" => self.step(1.0, 0.0),
            "ArrowUp" => self.step(0.0, 1.0),
            "ArrowDown" => self.step(0.0, -1.0),
            "PageUp" | "PageDown" => {
                let by = if key == "PageUp" {
                    TILT_STEP
                } else {
                    -TILT_STEP
                };
                if let Some(solid) = self.in_solid() {
                    event.prevent_default();
                    solid.tilt(by);
                }
            }
            _ => {}
        }
    }

    /// Zones without a mouse. Returns whether the key was for that.
    fn zone_key(&mut self, event: &KeyboardEvent, key: &str) -> bool {
        let drag = match self.gesture {
            None => None,
            Some(Gesture::Zone {
                pointer: None,
                start,
                end,
            }) => Some((start, end)),
            Some(_) => return false,
        };
        if !matches!(self.tool.tool, Tool::Zone(_)) {
            return false;
        }
        if let ("Enter", Some((start, end))) = (key, drag) {
            self.cancel_gesture();
            self.use_tool(start, end);
            self.leave_map();
            return true;
        }
        let arrows = ["ArrowRight", "ArrowDown", "ArrowLeft", "ArrowUp"];
        let Some(arrow) = arrows.iter().position(|it| *it == key) else {
            return false;
        };
        if !event.shift_key() {
            return false;
        }
        let turn = match &self.solid {
            Some(solid) if self.is_solid => solid.quarter(),
            _ => self.show.camera.turn(),
        };
        let first = || self.cell_on_map(self.middle());
        let Some((start, end)) = drag.or_else(|| {
            let cell = self.selected.or_else(first)?;
            Some((cell, cell))
        }) else {
            return true;
        };
        let grid = &self.city.world.terrain().grid;
        let (x, y) = end;
        let next = match (arrow + 4 - turn) % 4 {
            0 => Some((x + 1, y)),
            1 => Some((x, y + 1)),
            2 => x.checked_sub(1).map(|x| (x, y)),
            _ => y.checked_sub(1).map(|y| (x, y)),
        };
        if let Some(next) = next.filter(|&(x, y)| x < grid.width && y < grid.height) {
            self.preview_zone(None, start, next);
        }
        true
    }

    /// The next place where the city's roads leave the map.
    pub fn look_at_connection(&mut self) {
        let gates = prism_game::streets::connections(&self.city);
        if gates.is_empty() {
            self.say(
                "No outside road connection. Build a road to the map edge.",
                Mood::Bad,
            );
            return;
        }
        let at = self.next_connection % gates.len();
        self.next_connection = at + 1;
        let cell = gates[at];
        self.selected = Some(cell);
        self.look_at(cell, true);
        self.show_inspector();
        let text = format!("Outside road connection {} of {}.", at + 1, gates.len());
        self.say(&text, Mood::Good);
    }
}
