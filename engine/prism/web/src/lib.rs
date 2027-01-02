//! The game on a page: what players see and do there, ported from `src/app/`.

// A player or a save must not stop the game.
#![deny(clippy::unwrap_used)]

mod app;
mod binding_language;
mod bindings;
mod budget;
mod choices;
mod city;
mod crew;
mod custom_challenge;
mod events;
mod gamepad;
mod gl;
mod history;
mod hooks;
mod housing;
mod hud;
mod inspector;
mod layers;
mod map;
#[cfg(any(test, target_feature = "atomics"))]
mod memory;
mod menu;
mod page;
mod planning;
mod preview;
mod quicksave_backup;
mod reading;
mod save_files;
mod search;
mod slots;
mod solid;
mod sound;
mod storage;
mod ticks;
mod transit;
mod tutorial_language;

use prism_city::city::City;
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;

#[cfg(target_feature = "atomics")]
#[global_allocator]
static MEMORY: memory::Memory = memory::Memory::new();

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    // This only runs on the page, but the thread for ticks has the same hook.
    std::panic::set_hook(Box::new(|panic| {
        web_sys::console::error_1(&panic.to_string().into());
        if web_sys::window().is_some() {
            hud::show_stopped();
        }
    }));
    let root: web_sys::Element = page::find("#app").ok_or("no place for the game")?;
    reading::Reading::kept().show();
    root.set_inner_html(include_str!("page.html"));
    let city = City::starter().map_err(|error| error.0)?;
    app::start(city).inspect_err(|error| {
        let reason = error.as_string().unwrap_or_default();
        root.set_text_content(Some(&format!("Civic Foundry cannot start. {reason}")));
    })
}
