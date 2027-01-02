//! Keeps cities in the browser.

use js_sys::futures::{JsFuture, spawn_local};
use js_sys::{Array, Function, JsString, Reflect, Uint8Array};
use prism_city::city::{City, CityError};
use prism_game::news::Muted;
use prism_game::panels::mods;
use prism_game::reading::{Contrast, Size};
use prism_game::scene::palette::Colors;
use prism_game::sound::{GROUPS, Group, Levels, Volume};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{ReadableStream, ReadableStreamDefaultReader, Storage as BrowserStorage};

use crate::app::Shared;
use crate::hud::Mood;
use crate::page;

/// The names under which the game has always kept cities.
const PLAIN: &str = "civic-foundry-save-v7";
const OLD: &str = "civic-foundry-save-v6";
const PACKED: &str = "civic-foundry-save-compressed";
/// What the player chose for the light on the map.
const DAYLIGHT: &str = "civic-foundry-daylight";
const LAYER_COLORS: &str = "civic-foundry-layer-colors";
pub const CLEAR_COLORS: &str = "clear";
const TUTORIAL_LANGUAGE: &str = "civic-foundry-tutorial-language";
const SOUND_CAPTIONS: &str = "civic-foundry-sound-captions";
/// How the choice of captions is called in the list.
pub const SHOWN: &str = "on";
const TEXT_SIZE: &str = "civic-foundry-text-size";
const CONTRAST: &str = "civic-foundry-contrast";
const MUTED_NEWS: &str = "civic-foundry-muted-news";
pub const ALWAYS_DAY: &str = "always-day";
const VOLUME: &str = "civic-foundry-volume";
pub(super) const PREFIX: &str = "civic-gzip:";
/// Shorter saves are kept as they are.
const LEAST_TO_PACK: usize = 900_000;
/// How many bytes become text at once.
const CHUNK: usize = 16_384;

const RECOVERY_HELP: &str =
    "Use Menu → Recover another stored copy to try another stored browser copy.";
const NOT_KEPT: &str = "Browser storage could not save the city. This copy is available until you close or reload the game.";

/// The slot chosen by the regular Load operation. Other slots are only
/// considered after the player explicitly requests recovery.
#[derive(Clone, Copy)]
enum Slot {
    Memory,
    Packed,
    Plain,
    Old,
}

impl Slot {
    fn alternatives(self) -> &'static [&'static str] {
        match self {
            Self::Memory => &[PACKED, PLAIN, OLD],
            Self::Packed => &[PLAIN, OLD],
            Self::Plain => &[OLD],
            Self::Old => &[],
        }
    }
}

/// What this session knows about saves.
#[derive(Default)]
pub struct Storage {
    /// The last save, in case the browser keeps none.
    last: Option<String>,
    /// Whether the last save is only here.
    is_only_here: bool,
    /// Counts, so that an earlier one that takes longer changes nothing.
    saves: u32,
    loads: u32,
    recovery: Option<Slot>,
}

impl Storage {
    /// A city that is being loaded will not replace another one any more.
    pub fn forget_loads(&mut self) {
        self.loads += 1;
        self.recovery = None;
    }

    /// Gives every asynchronous load path the same cancellation token.
    pub fn load_token(&self) -> (u32, u32) {
        (self.loads, self.saves)
    }

    pub fn can_recover(&self) -> bool {
        self.recovery.is_some()
    }

    pub fn has_city(&self) -> bool {
        self.last.is_some() || [PACKED, PLAIN, OLD].iter().any(|it| kept(it).is_some())
    }
}

fn browser() -> Option<BrowserStorage> {
    page::window().local_storage().ok().flatten()
}

fn kept(name: &str) -> Option<String> {
    browser()?.get_item(name).ok().flatten()
}

/// Keyboard preferences belong to this browser profile, never a saved city.
const BINDINGS: &str = "civic-foundry-keybindings-v1";
const GAMEPAD_NAVIGATION: &str = "civic-foundry-gamepad-navigation";
const BINDING_LANGUAGE: &str = "civic-foundry-binding-language";

pub fn bindings() -> prism_game::keys::bindings::Bindings {
    kept(BINDINGS)
        .filter(|s| s.len() <= 16_384)
        .and_then(|s| serde_json::from_str(&s).ok())
        .map(prism_game::keys::bindings::Bindings::from_choices)
        .unwrap_or_default()
}

pub fn keep_bindings(bindings: &prism_game::keys::bindings::Bindings) -> bool {
    let Some(storage) = browser() else {
        return false;
    };
    if bindings.choices().is_empty() {
        return storage.remove_item(BINDINGS).is_ok();
    }
    serde_json::to_string(bindings.choices())
        .ok()
        .is_some_and(|text| storage.set_item(BINDINGS, &text).is_ok())
}

/// Autosave history is opt-in and belongs to the browser, not a city.
const AUTOSAVE_HISTORY: &str = "civic-foundry-autosave-history";

pub fn autosave_history() -> bool {
    kept(AUTOSAVE_HISTORY).as_deref() == Some("on")
}

pub fn keep_autosave_history(enabled: bool) -> bool {
    let Some(storage) = browser() else {
        return false;
    };
    if enabled {
        storage.set_item(AUTOSAVE_HISTORY, "on").is_ok()
    } else {
        storage.remove_item(AUTOSAVE_HISTORY).is_ok()
    }
}

/// Reads at most three persistent keys, stopping at the first present value. A read
/// error must not make a lower priority copy look like the requested quicksave.
pub fn quicksave_for_backup(choice: &str) -> Result<Option<(&'static str, String)>, JsValue> {
    const ORDER: &[(&str, &str)] = &[(PACKED, "compressed"), (PLAIN, "plain"), (OLD, "legacy")];
    let browser = browser().ok_or("no storage")?;
    for &(key, label) in ORDER {
        if (choice == "first" || choice == label)
            && let Some(raw) = browser.get_item(key)?
        {
            return Ok(Some((label, raw)));
        }
    }
    Ok(None)
}

/// Whether the player wants that it is always day.
pub fn is_always_day() -> bool {
    kept(DAYLIGHT).as_deref() == Some(ALWAYS_DAY)
}

pub fn keep_daylight(is_always_day: bool) {
    // Without storage, it holds until the game is closed.
    if let Some(browser) = browser() {
        let _ = if is_always_day {
            browser.set_item(DAYLIGHT, ALWAYS_DAY)
        } else {
            browser.remove_item(DAYLIGHT)
        };
    }
}

/// The colors that the player wants for map layers.
pub fn colors() -> Colors {
    if kept(LAYER_COLORS).as_deref() == Some(CLEAR_COLORS) {
        Colors::Clear
    } else {
        Colors::Usual
    }
}

pub fn keep_colors(colors: Colors) {
    // Without storage, it holds until the game is closed.
    if let Some(browser) = browser() {
        let _ = match colors {
            Colors::Clear => browser.set_item(LAYER_COLORS, CLEAR_COLORS),
            Colors::Usual => browser.remove_item(LAYER_COLORS),
        };
    }
}

pub fn gamepad_navigation() -> bool {
    kept(GAMEPAD_NAVIGATION).as_deref() == Some("on")
}

pub fn keep_gamepad_navigation(enabled: bool) {
    keep_choice(GAMEPAD_NAVIGATION, if enabled { "on" } else { "off" });
}

pub fn binding_language() -> crate::tutorial_language::Language {
    crate::tutorial_language::Language::from_id(kept(BINDING_LANGUAGE).as_deref().unwrap_or(""))
}

pub fn keep_binding_language(language: crate::tutorial_language::Language) {
    keep_choice(BINDING_LANGUAGE, language.id());
}

pub fn tutorial_language() -> crate::tutorial_language::Language {
    crate::tutorial_language::Language::from_id(kept(TUTORIAL_LANGUAGE).as_deref().unwrap_or(""))
}

pub fn keep_tutorial_language(language: crate::tutorial_language::Language) {
    keep_choice(TUTORIAL_LANGUAGE, language.id());
}

/// How large the player wants texts and panels.
pub fn text_size() -> Size {
    let kept = kept(TEXT_SIZE);
    kept.and_then(|it| Size::of_id(&it)).unwrap_or_default()
}

pub fn keep_text_size(size: Size) {
    keep_choice(TEXT_SIZE, size.id());
}

/// How much the player wants texts and panels to stand out.
pub fn contrast(wants_more: bool) -> Contrast {
    Contrast::chosen(kept(CONTRAST).as_deref(), wants_more)
}

pub fn keep_contrast(contrast: Contrast) {
    keep_choice(CONTRAST, contrast.id());
}

fn keep_choice(name: &str, id: &str) {
    // Without storage, it holds until the game is closed.
    if let Some(browser) = browser() {
        let _ = browser.set_item(name, id);
    }
}

/// How loud the player wants the game.
pub fn volume() -> Volume {
    let kept = kept(VOLUME);
    kept.and_then(|it| Volume::of_id(&it)).unwrap_or_default()
}

pub fn keep_volume(volume: Volume) {
    // Without storage, it holds until the game is closed.
    if let Some(browser) = browser() {
        let _ = match volume {
            Volume::Off => browser.remove_item(VOLUME),
            _ => browser.set_item(VOLUME, volume.id()),
        };
    }
}

/// Whether the player wants to read what can be heard.
pub fn sound_captions() -> bool {
    kept(SOUND_CAPTIONS).is_some_and(|it| it == SHOWN)
}

pub fn keep_sound_captions(is_shown: bool) {
    keep_choice(SOUND_CAPTIONS, if is_shown { SHOWN } else { "off" });
}

/// How loud the player wants each kind of sound.
pub fn sound_levels() -> Levels {
    let mut levels = Levels::default();
    for group in GROUPS {
        let kept = kept(&format!("{VOLUME}-{}", group.id()));
        if let Some(volume) = kept.and_then(|it| Volume::of_id(&it)) {
            levels.set(group, volume);
        }
    }
    levels
}

pub fn keep_sound_level(group: Group, volume: Volume) {
    keep_choice(&format!("{VOLUME}-{}", group.id()), volume.id());
}

/// The kinds of news that the player muted. They go for all cities in this browser.
pub fn muted_news() -> Muted {
    Muted::read(&kept(MUTED_NEWS).unwrap_or_default())
}

pub fn keep_muted_news(muted: &Muted) {
    // Without storage, it holds until the game is closed.
    if let Some(browser) = browser() {
        let _ = browser.set_item(MUTED_NEWS, &muted.text());
    }
}

/// Sends bytes through a `CompressionStream` or `DecompressionStream`.
pub async fn through(bytes: &[u8], stream: &str) -> Result<Vec<u8>, JsValue> {
    let out = web_sys::Response::new_with_opt_readable_stream(Some(&pipe(bytes, stream)?))?;
    let buffer = JsFuture::from(out.array_buffer()?).await?;
    Ok(Uint8Array::new(&buffer).to_vec())
}

/// Unpacks bytes that anyone may have made. `None` if more than `most` bytes come out, of
/// which it reads no more: a small file can hold more than the browser has room for.
pub async fn unpack_at_most(bytes: &[u8], most: usize) -> Result<Option<Vec<u8>>, JsValue> {
    let out = pipe(bytes, "DecompressionStream")?;
    let reader: ReadableStreamDefaultReader = out.get_reader().dyn_into()?;
    let mut all = Vec::new();
    loop {
        let part = JsFuture::from(reader.read()).await?;
        if Reflect::get(&part, &"done".into())?.is_truthy() {
            return Ok(Some(all));
        }
        let part: Uint8Array = Reflect::get(&part, &"value".into())?.dyn_into()?;
        if all.len() + part.length() as usize > most {
            // Whether it stops well does not matter, as nobody reads on.
            let _ = JsFuture::from(reader.cancel()).await;
            return Ok(None);
        }
        all.extend(part.to_vec());
    }
}

fn pipe(bytes: &[u8], stream: &str) -> Result<ReadableStream, JsValue> {
    let global = js_sys::global();
    let maker: Function = Reflect::get(&global, &stream.into())?.dyn_into()?;
    let stream = Reflect::construct(&maker, &Array::of1(&"gzip".into()))?;
    // Browsers need not take bytes from memory that a thread shares.
    let bytes = Uint8Array::from(bytes);
    let source = web_sys::Response::new_with_opt_buffer_source(Some(&bytes))?;
    let body = source.body().ok_or("no bytes")?;
    let pipe: Function = Reflect::get(&body, &"pipeThrough".into())?.dyn_into()?;
    let out = pipe.call1(&body, &stream)?;
    out.dyn_into()
}

async fn pack(json: &str) -> Result<String, JsValue> {
    let bytes = through(json.as_bytes(), "CompressionStream").await?;
    let mut binary = String::new();
    for chunk in bytes.chunks(CHUNK) {
        // Each byte becomes the character with its number.
        binary.extend(chunk.iter().map(|&it| char::from(it)));
    }
    Ok(PREFIX.to_owned() + &page::window().btoa(&binary)?)
}

async fn unpack(text: String) -> Result<String, JsValue> {
    let Some(packed) = text.strip_prefix(PREFIX) else {
        return Ok(text);
    };
    let binary = page::window().atob(packed)?;
    let bytes: Vec<_> = binary.chars().map(|it| it as u8).collect();
    let json = through(&bytes, "DecompressionStream").await?;
    String::from_utf8(json).map_err(|_| "This save is damaged.".into())
}

fn keep(text: &str) -> Result<(), JsValue> {
    let browser = browser().ok_or("no storage")?;
    if text.starts_with(PREFIX) {
        // Leaves a save that older games can read.
        browser.set_item(PACKED, text)
    } else {
        browser.set_item(PLAIN, text)?;
        browser.remove_item(PACKED)
    }
}

pub fn save(app: &Shared) {
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    if state.is_choosing_city() {
        return;
    }
    if state.is_broken {
        state.say(
            "Save was kept unchanged. Use Load to recover from the simulation error.",
            Mood::Bad,
        );
        return;
    }
    let Ok(json) = serde_json::to_string(&state.city.saved()) else {
        state.say("The city could not be saved.", Mood::Bad);
        return;
    };
    let (tick, moment) = (state.city.tick, state.moment());
    state.reset_slots();
    state.storage.recovery = None;
    state.storage.saves += 1;
    let own = state.storage.saves;
    state.storage.last = Some(json.clone());
    state.storage.is_only_here = true;
    drop(state);
    let app = app.clone();
    spawn_local(async move {
        let packed = if json.encode_utf16().count() < LEAST_TO_PACK {
            None
        } else {
            pack(&json).await.ok()
        };
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        if own != state.storage.saves {
            return;
        }
        let packed = packed.filter(|it| it.len() < json.len());
        if keep(packed.as_ref().unwrap_or(&json)).is_ok() {
            state.storage.is_only_here = false;
            state.kept_at = moment;
            state.say(&format!("City saved at tick {tick}."), Mood::Good);
        } else {
            state.say(NOT_KEPT, Mood::Bad);
        }
    });
}

pub fn load_error(error: &CityError) -> String {
    match error {
        CityError::Newer => "This city was saved by a newer version of Civic Foundry.".to_owned(),
        CityError::Save => "This save cannot be opened.".to_owned(),
        CityError::Damaged(part) => {
            format!("This save is damaged: {}.", part.replace('_', " "))
        }
        CityError::Mods(error) => mods::why_save_fails(error),
        CityError::UnknownBuilding(id) => {
            format!("This save has a building “{id}” that neither the game nor its mods know.")
        }
    }
}

pub fn load(app: &Shared) {
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    state.forget_weather();
    state.reset_slots();
    state.storage.forget_loads();
    let token = state.storage.load_token();
    let mut text = state.storage.last.clone();
    let mut slot = Slot::Memory;
    if !state.storage.is_only_here {
        if let Some(current) = kept(PACKED) {
            (text, slot) = (Some(current), Slot::Packed);
        } else if let Some(current) = kept(PLAIN) {
            (text, slot) = (Some(current), Slot::Plain);
        } else if let Some(old) = kept(OLD) {
            (text, slot) = (Some(old), Slot::Old);
        }
    }
    let Some(text) = text else {
        state.say("No save exists", Mood::Bad);
        return;
    };
    drop(state);
    let app = app.clone();
    spawn_local(async move {
        let json = unpack(text).await;
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        if token != state.storage.load_token() {
            return;
        }
        let json = json.map_err(|error| {
            let text = error.dyn_ref::<js_sys::Error>().map(js_sys::Error::message);
            text.or_else(|| error.dyn_ref::<JsString>().cloned())
                .map_or_else(|| "Load failed".to_owned(), String::from)
        });
        let city = json.and_then(|it| City::load(it.as_bytes()).map_err(|it| load_error(&it)));
        match city {
            Err(text) => {
                // Do not parse or load an older save during ordinary Load.
                // Only advertise recovery if another browser slot exists.
                if slot.alternatives().iter().any(|&name| kept(name).is_some()) {
                    state.storage.recovery = Some(slot);
                    state.say(&format!("{text} {RECOVERY_HELP}"), Mood::Bad);
                } else {
                    state.say(&text, Mood::Bad);
                }
            }
            Ok(city) => {
                state.open_city(city);
                if matches!(slot, Slot::Old)
                    && let Ok(json) = serde_json::to_string(&state.city.saved())
                {
                    // The old one stays, so nothing is lost if the browser has no room.
                    let _ = keep(&json);
                    state.storage.last = Some(json);
                }
                let tick = state.city.tick;
                state.say(&format!("City loaded at tick {tick}."), Mood::Good);
            }
        }
    });
}

/// Tries only the other, older-priority browser slots, in priority order.
/// A recovery never rewrites any slot (including the legacy V6 slot).
pub fn recover(app: &Shared) {
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    let Some(source) = state.storage.recovery else {
        state.say("No save recovery is pending.", Mood::Bad);
        return;
    };
    state.reset_slots();
    state.storage.loads += 1;
    let token = state.storage.load_token();
    drop(state);
    let app = app.clone();
    spawn_local(async move {
        for name in source.alternatives() {
            let Some(text) = kept(name) else { continue };
            let decoded = unpack(text).await;
            let Ok(mut state) = app.try_borrow_mut() else {
                return;
            };
            if token != state.storage.load_token() {
                return;
            }
            let Ok(json) = decoded else { continue };
            let Ok(city) = City::load(json.as_bytes()) else {
                continue;
            };
            state.forget_weather();
            state.storage.recovery = None;
            state.open_city(city);
            let tick = state.city.tick;
            state.say(
                &format!("Recovered another stored copy at tick {tick}. Save explicitly to replace the browser save."),
                Mood::Good,
            );
            return;
        }
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        if token == state.storage.load_token() {
            state.say("No other stored copy could be opened. Your current city and stored saves were kept.", Mood::Bad);
        }
    });
}

/// A small map with a coast, as players can bring their own.
pub fn example_ground() -> String {
    const SIDE: usize = 8;
    let cells = || (0..SIDE * SIDE).map(|cell| cell % SIDE);
    let elevation: Vec<_> = cells().map(|x| x as i32 - 3).collect();
    let is_coast = |x| if x == SIDE - 1 { "coast" } else { "none" };
    let water: Vec<_> = cells().map(is_coast).collect();
    let ground = serde_json::json!({
        "format": "civic-foundry-terrain-v1",
        "width": SIDE,
        "height": SIDE,
        "metersPerCell": 30,
        "seed": 57,
        "elevationMeters": elevation,
        "waterClass": water,
    });
    format!("{ground:#}\n")
}
