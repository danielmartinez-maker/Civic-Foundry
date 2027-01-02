//! Opt-in standard-controller inspection. No gamepad input reaches construction commands.
use js_sys::{Array, Function, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Element;

use crate::{app::App, page, storage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Right,
    Down,
    Left,
    Up,
    Inspect,
    Clear,
}

// Standard Gamepad API button indices, in the same view-relative order as the map arrows.
const BUTTONS: [u32; 6] = [15, 13, 14, 12, 0, 1];
const INPUTS: [Input; 6] = [
    Input::Right,
    Input::Down,
    Input::Left,
    Input::Up,
    Input::Inspect,
    Input::Clear,
];

#[derive(Default)]
struct Edges {
    device: Option<(u32, String)>,
    prior: u8,
    armed: bool,
}

impl Edges {
    fn sample(&mut self, device: Option<(u32, String, u8)>) -> Option<Input> {
        let Some((index, id, mask)) = device else {
            *self = Self::default();
            return None;
        };
        if self
            .device
            .as_ref()
            .is_none_or(|(old_index, old_id)| *old_index != index || *old_id != id)
        {
            *self = Self {
                device: Some((index, id)),
                ..Self::default()
            };
        }
        if mask == 0 {
            self.armed = true;
        }
        let pressed = mask & !self.prior;
        self.prior = mask;
        if self.armed && mask.count_ones() == 1 && pressed != 0 {
            INPUTS.get(pressed.trailing_zeros() as usize).copied()
        } else {
            None
        }
    }
}

#[derive(Default)]
pub struct Navigation {
    pub enabled: bool,
    edges: Edges,
}

impl Navigation {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..Self::default()
        }
    }

    fn next(&mut self, blocked: bool) -> Option<Input> {
        if !self.enabled || blocked {
            self.edges = Edges::default();
            return None;
        }
        self.edges.sample(read())
    }
}

fn property(object: &JsValue, name: &str) -> Option<JsValue> {
    Reflect::get(object, &name.into()).ok()
}

/// Unsupported, disconnected or nonstandard devices never produce input.
fn read() -> Option<(u32, String, u8)> {
    let navigator = page::window().navigator();
    let method = property(navigator.as_ref(), "getGamepads")?
        .dyn_into::<Function>()
        .ok()?;
    let pads = method
        .call0(navigator.as_ref())
        .ok()?
        .dyn_into::<Array>()
        .ok()?;
    for pad in pads.iter() {
        if pad.is_null() || pad.is_undefined() {
            continue;
        }
        if property(&pad, "connected").and_then(|it| it.as_bool()) != Some(true)
            || property(&pad, "mapping")
                .and_then(|it| it.as_string())
                .as_deref()
                != Some("standard")
        {
            continue;
        }
        let index = property(&pad, "index")?.as_f64()?;
        if !index.is_finite() || index < 0.0 || index > f64::from(u32::MAX) {
            return None;
        }
        let id = property(&pad, "id")?.as_string()?;
        let buttons = property(&pad, "buttons")?.dyn_into::<Array>().ok()?;
        let mut mask = 0_u8;
        for (bit, button) in BUTTONS.into_iter().enumerate() {
            if property(&buttons.get(button), "pressed")?.as_bool()? {
                mask |= 1 << bit;
            }
        }
        return Some((index as u32, id, mask));
    }
    None
}

impl App {
    pub fn choose_gamepad_navigation(&mut self, enabled: bool) {
        self.gamepad = Navigation::new(enabled);
        storage::keep_gamepad_navigation(enabled);
        self.show_gamepad_navigation();
    }

    pub fn show_gamepad_navigation(&self) {
        page::set_value(
            "#gamepad-navigation",
            if self.gamepad.enabled { "on" } else { "off" },
        );
    }

    pub fn poll_gamepad(&mut self) {
        if !self.gamepad.enabled {
            return;
        }
        // Do not steal focus from any native control, modal, or ongoing edit.
        let blocked = self.gesture.is_some()
            || page::document().hidden()
            || page::find::<Element>("dialog[open]").is_some()
            || page::document().active_element().is_some_and(|element| {
                element.id() != "world"
                    && page::closest::<Element>(
                        &element,
                        "button, summary, input, select, textarea, [contenteditable]:not([contenteditable=\"false\"]), [role=\"textbox\"]",
                    )
                    .is_some()
            });
        if let Some(input) = self.gamepad.next(blocked) {
            self.gamepad_inspection(input);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(edges: &mut Edges, index: u32, mask: u8) -> Option<Input> {
        edges.sample(Some((index, "test".to_owned(), mask)))
    }

    #[test]
    fn disabled_and_blocked_modes_do_not_poll_and_require_neutral_again() {
        let mut navigation = Navigation::default();
        assert_eq!(navigation.next(false), None);
        navigation.enabled = true;
        assert_eq!(sample(&mut navigation.edges, 0, 0), None);
        assert_eq!(sample(&mut navigation.edges, 0, 1), Some(Input::Right));
        assert_eq!(navigation.next(true), None);
        assert_eq!(sample(&mut navigation.edges, 0, 1), None);
        assert_eq!(sample(&mut navigation.edges, 0, 0), None);
        assert_eq!(sample(&mut navigation.edges, 0, 1), Some(Input::Right));
    }

    #[test]
    fn neutral_reconnect_and_single_rising_edge() {
        let mut edges = Edges::default();
        assert_eq!(sample(&mut edges, 0, 1), None);
        assert_eq!(sample(&mut edges, 0, 0), None);
        assert_eq!(sample(&mut edges, 0, 1), Some(Input::Right));
        assert_eq!(sample(&mut edges, 0, 1), None);
        assert_eq!(sample(&mut edges, 0, 3), None);
        assert_eq!(sample(&mut edges, 0, 2), None);
        assert_eq!(sample(&mut edges, 0, 0), None);
        assert_eq!(sample(&mut edges, 0, 16), Some(Input::Inspect));
        assert_eq!(sample(&mut edges, 1, 16), None);
        assert_eq!(edges.sample(None), None);
        assert_eq!(sample(&mut edges, 1, 32), None);
        assert_eq!(sample(&mut edges, 1, 0), None);
        assert_eq!(sample(&mut edges, 1, 32), Some(Input::Clear));
    }
}
