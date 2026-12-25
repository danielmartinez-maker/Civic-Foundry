//! The note beside the pointer that says what a tool would do there.

use web_sys::{HtmlElement, PointerEvent};

use prism_game::preview;

use crate::app::App;
use crate::map::Gesture;
use crate::{menu, page};

const NOTE: &str = "[data-preview]";
/// So that moving across the map tries nothing.
const REST_MS: f64 = 100.0;
/// The money and the city change while time runs.
const FRESH_MS: f64 = 1_000.0;

/// What was tried last.
#[derive(Debug, Default)]
pub struct Note {
    /// The tool, the cells and how many edits there were.
    on: Option<(&'static str, [usize; 2], u64)>,
    /// When the pointer came there.
    since: f64,
    /// When it was tried, and at which tick of the city.
    tried: Option<(f64, u64)>,
    /// Something was just built here, and players know that the place is taken now.
    is_done: bool,
}

impl App {
    /// The pointer moved over the map, also in the middle of a drag.
    pub fn point_at(&mut self, event: &PointerEvent) {
        self.pointed = Some(self.on_map(event.client_x(), event.client_y()));
    }

    /// Where the tool would be used if the player let go now.
    fn aim(&self) -> Option<(&'static str, [usize; 2], u64)> {
        let pointed = || self.pointed.and_then(|it| self.cell_on_map(it));
        let end = self.marked.or_else(pointed)?;
        let start = match self.gesture {
            None => end,
            Some(Gesture::Road { start, .. } | Gesture::Zone { start, .. }) => start,
            // The map moves.
            Some(Gesture::Move { .. }) => return None,
        };
        let is_idle = menu::is_menu_open() || self.is_broken;
        (!is_idle).then(|| {
            (
                self.tool.id,
                [start, end].map(|it| self.index(it)),
                self.edits,
            )
        })
    }

    /// Tries the tool once the pointer rests, and writes what came of it beside the pointer.
    pub fn show_preview(&mut self, time: f64) {
        let on = self.aim();
        if self.note.on != on {
            let is_done = match (self.note.on, on) {
                (Some((tool, [_, end], edits)), Some((now, [_, at], after))) => {
                    (tool, end) == (now, at) && edits != after
                }
                _ => false,
            };
            self.note = Note {
                on,
                since: time,
                tried: None,
                is_done,
            };
            page::set_hidden(NOTE, true);
        }
        let Some((_, cells, _)) = on.filter(|_| !self.note.is_done) else {
            return;
        };
        let is_due = match self.note.tried {
            None => time - self.note.since >= REST_MS,
            Some((at, tick)) => tick != self.city.tick && time - at >= FRESH_MS,
        };
        if is_due {
            self.note.tried = Some((time, self.city.tick));
            let preview = preview::of(&self.city, self.tool, cells);
            page::set_hidden(NOTE, preview.is_none());
            if let Some(preview) = preview {
                page::write(NOTE, &preview.text);
                if self.marked.is_some() && !matches!(self.gesture, Some(Gesture::Zone { .. })) {
                    // Those who cannot see the note hear this.
                    let hint = format!("{}. Enter to go on, Esc to stop.", preview.text);
                    page::write("[data-tool-hint]", &hint);
                }
                if let Some(note) = page::find::<HtmlElement>(NOTE) {
                    page::set_class(&note, "refused", !preview.is_possible);
                }
            }
        }
        if self.note.tried.is_some() {
            self.place_note();
        }
    }

    /// Beside the pointer or the marked cell, on the side where there is more room.
    fn place_note(&self) {
        let at = match self.marked {
            Some(cell) => self.point_of(cell),
            None => self.pointed,
        };
        let (Some(at), Some(note)) = (at, page::find::<HtmlElement>(NOTE)) else {
            return;
        };
        let is_left = at.x > self.middle().x;
        page::set_class(&note, "before", is_left);
        // Browsers enlarge its place with it.
        let factor = self.reading.size.factor();
        // The page may refuse, and then the note stays where it was.
        let _ = note
            .style()
            .set_property("left", &format!("{}px", at.x / factor));
        let _ = note
            .style()
            .set_property("top", &format!("{}px", at.y / factor));
    }
}
