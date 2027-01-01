//! Gives players a city as a file, and opens such files.

use js_sys::futures::{JsFuture, spawn_local};
use js_sys::{Array, Uint8Array};
use prism_city::city::City;
use prism_city::definitions::read as read_file;
use prism_city::recording::Recording;
use prism_domain::mods::ModFile;
use prism_game::panels::mods::{self, LARGEST_MOD};
use prism_game::save_files::{
    LARGEST_CITY, LARGEST_FILE, Source, TOO_LARGE, is_packed, name, question,
};
use prism_game::tables::{NOTHING, Table};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Blob, BlobPropertyBag, Element, File, HtmlAnchorElement, HtmlElement, HtmlInputElement, Url,
};

use crate::app::{App, Shared};
use crate::hud::Mood;
use crate::page;
use crate::slots::NOTE;
use crate::storage::{load_error, through, unpack_at_most};

pub const QUESTION: &str = "[data-file-question]";
pub const CITY_FIELD: &str = "#city-file";
pub const MOD_FIELD: &str = "#mod-file";
const NOT_READ: &str = "This file could not be read.";
/// Until then the browser has begun to write the file.
const KEEP_ADDRESS_MS: i32 = 60_000;

/// Lets the browser write a file, where it puts all others.
pub fn hand_over(name: &str, bytes: &[u8]) -> Result<(), JsValue> {
    let options = BlobPropertyBag::new();
    // As something else, some browsers would change the name.
    options.set_type("application/octet-stream");
    let parts = Array::of1(&Uint8Array::from(bytes));
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options)?;
    let address = Url::create_object_url_with_blob(&blob)?;
    let link: HtmlAnchorElement = page::document().create_element("a")?.unchecked_into();
    link.set_href(&address);
    link.set_download(name);
    link.click();
    let forget = Closure::once_into_js(move || {
        let _ = Url::revoke_object_url(&address);
    });
    page::window()
        .set_timeout_with_callback_and_timeout_and_arguments_0(
            forget.unchecked_ref(),
            KEEP_ADDRESS_MS,
        )
        .map(|_| ())
}

fn tell(state: &mut App, text: &str) {
    page::write(NOTE, text);
    state.note_edit(text);
}

/// Makes a file of the city on the map.
pub fn download(app: &Shared) {
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    if state.slots.is_busy {
        return;
    }
    state.reset_slots();
    if state.is_broken {
        return tell(
            &mut state,
            "This city has stopped and makes no file. Load another one.",
        );
    }
    let Some(city) = state.city.save_file() else {
        return tell(&mut state, "The city could not be downloaded.");
    };
    let (tick, moment) = (state.city.tick, state.moment());
    state.slots.is_busy = true;
    drop(state);
    let app = app.clone();
    spawn_local(async move {
        // Without packing the file is larger, but it works.
        let packed = through(&city, "CompressionStream").await.ok();
        let bytes = packed.as_deref().unwrap_or(&city);
        let file = name(Source::Map, Some(tick), is_packed(bytes));
        let result = hand_over(&file, bytes);
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        state.slots.is_busy = false;
        if result.is_ok() {
            state.kept_at = moment;
            tell(&mut state, &format!("Downloaded as {file}."));
        } else {
            tell(&mut state, "The city could not be downloaded.");
        }
    });
}

/// Makes a file of what the player did, for reports of errors. A city that has stopped has one
/// too: whoever plays it again sees where it stops.
pub fn download_recording(app: &Shared) {
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    if state.slots.is_busy {
        return;
    }
    state.reset_slots();
    let Some(recording) = Recording::of(&state.city).and_then(|it| it.file()) else {
        return tell(
            &mut state,
            "Nothing was changed yet, so there is nothing to record.",
        );
    };
    let tick = state.city.tick;
    state.slots.is_busy = true;
    drop(state);
    let app = app.clone();
    spawn_local(async move {
        let packed = through(&recording, "CompressionStream").await.ok();
        let bytes = packed.as_deref().unwrap_or(&recording);
        let file = name(Source::Recording, Some(tick), is_packed(bytes));
        let result = hand_over(&file, bytes);
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        state.slots.is_busy = false;
        match result {
            Ok(()) => tell(&mut state, &format!("Downloaded as {file}.")),
            Err(_) => tell(&mut state, "The recording could not be downloaded."),
        }
    });
}

/// Makes a file of numbers of the city for other programs.
pub fn download_table(app: &Shared, table: Table) {
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    if state.slots.is_busy {
        return;
    }
    state.reset_slots();
    let Some(text) = table.of(&state.city) else {
        return tell(&mut state, NOTHING);
    };
    let file = table.file(state.city.tick);
    match hand_over(&file, text.as_bytes()) {
        Ok(()) => tell(&mut state, &format!("Downloaded as {file}.")),
        Err(_) => tell(&mut state, "The table could not be downloaded."),
    }
}

/// Lets the player choose a file.
pub fn choose(field: &str) {
    if let Some(field) = page::find::<HtmlElement>(field) {
        field.click();
    }
}

async fn city_in(file: &File) -> Result<City, String> {
    if file.size() > LARGEST_FILE {
        return Err(TOO_LARGE.to_owned());
    }
    let bytes = JsFuture::from(file.array_buffer()).await;
    let bytes = Uint8Array::new(&bytes.map_err(|_| NOT_READ)?).to_vec();
    let json = if is_packed(&bytes) {
        let unpacked = unpack_at_most(&bytes, LARGEST_CITY).await;
        unpacked.map_err(|_| NOT_READ)?.ok_or(TOO_LARGE)?
    } else {
        bytes
    };
    City::load(&json).map_err(|it| load_error(&it))
}

async fn mod_in(file: &File) -> Result<ModFile, String> {
    if file.size() > LARGEST_MOD {
        return Err(mods::TOO_LARGE.to_owned());
    }
    let bytes = JsFuture::from(file.array_buffer()).await;
    let bytes = Uint8Array::new(&bytes.map_err(|_| NOT_READ)?).to_vec();
    read_file(&bytes).map_err(|it| mods::why_not(&it))
}

/// Adds the mod in the file that the player chose to the city.
pub fn read_mod(app: &Shared, control: Element) {
    let Some(field) = control.dyn_ref::<HtmlInputElement>() else {
        return;
    };
    let file = field.files().and_then(|it| it.item(0));
    // So that the same file can be chosen again.
    field.set_value("");
    let Some(file) = file else { return };
    let Ok(state) = app.try_borrow() else { return };
    let imports = state.imports;
    drop(state);
    let app = app.clone();
    spawn_local(async move {
        let file = mod_in(&file).await;
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        // It was meant for the city from before.
        if state.imports == imports {
            state.choose(&control, |app| app.add_mod(file));
        }
    });
}

/// Opens the file that the player chose, or asks first if progress would be lost.
pub fn read(app: &Shared, field: &Element) {
    let Some(field) = field.dyn_ref::<HtmlInputElement>() else {
        return;
    };
    let file = field.files().and_then(|it| it.item(0));
    // So that the same file can be chosen again.
    field.set_value("");
    let Some(file) = file else { return };
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    if state.slots.is_busy {
        return;
    }
    state.slots.is_busy = true;
    state.reset_slots();
    state.storage.forget_loads();
    let token = state.storage.load_token();
    page::write(NOTE, "Reading the file…");
    drop(state);
    let app = app.clone();
    spawn_local(async move {
        let city = city_in(&file).await;
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        state.slots.is_busy = false;
        if token != state.storage.load_token() {
            return;
        }
        page::write(NOTE, "");
        match city {
            Err(text) => tell(&mut state, &text),
            Ok(city) if state.kept_at == state.moment() => state.open_file(city),
            Ok(city) => {
                page::write_html(QUESTION, &question(&file.name(), &city));
                state.opening = Some(city);
                page::focus(r#"[data-file-do="keep"]"#);
            }
        }
    });
}

/// What the player answered to the question.
pub fn answer(app: &Shared, answer: &str) {
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    let city = state.opening.take();
    page::write_html(QUESTION, "");
    match city.filter(|_| answer == "open") {
        Some(city) => state.open_file(city),
        None => page::focus(r#"[data-action="choose-city-file"]"#),
    }
}

impl App {
    fn open_file(&mut self, city: City) {
        self.forget_weather();
        self.open_city(city);
        self.leave_menu();
        let tick = self.city.tick;
        self.say(
            &format!("City from the file opened at tick {tick}."),
            Mood::Good,
        );
    }
}
