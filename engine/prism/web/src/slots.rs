//! Keeps several cities in a database of the browser, next to the one of the button Save.
//!
//! A slot holds the city, packed, and beside it a line about the city, so that the menu does
//! not have to open them all. Both are written at once or not at all.

use js_sys::futures::{JsFuture, spawn_local};
use js_sys::{Array, Date, Object, Promise, Uint8Array};
use prism_city::city::City;
use prism_game::save_files::{Source, is_packed, name};
use prism_game::slots::{self, AUTOSAVE, About, Deed, Kept, Question, SLOTS};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Element, IdbDatabase, IdbObjectStore, IdbRequest, IdbTransaction, IdbTransactionMode,
};

use crate::app::{App, Shared, now};
use crate::hud::Mood;
use crate::page;
use crate::save_files::{QUESTION, hand_over};
use crate::storage::{load_error, through};

const DATABASE: &str = "civic-foundry";
const VERSION: u32 = 1;
const CITIES: &str = "cities";
const ABOUTS: &str = "abouts";

const AUTOSAVE_MS: f64 = 5.0 * 60_000.0;

const LIST: &str = "[data-slots]";
pub(crate) const NOTE: &str = "[data-slots-note]";
const NO_SLOTS: &str = "This browser keeps no save slots. Use Save in the top bar.";
const NOT_SAVED: &str = "The city could not be saved here. The browser may be out of room.";
const NOT_AUTOSAVED: &str = "The browser could not keep an autosave. Save the city yourself.";

/// What this session knows about the slots.
#[derive(Debug, Default)]
pub struct Slots {
    kept: Vec<Kept>,
    asked: Option<(String, Question)>,
    /// One thing after another, so that the last click wins.
    pub(crate) is_busy: bool,
    is_autosaving: bool,
    /// Said once, and not every few minutes.
    has_failed: bool,
    /// When the city was last saved by the game itself or opened.
    since: f64,
    /// The tick and the edits then.
    seen: (u64, u64),
}

/// Waits until a request has an answer.
async fn answer(request: &IdbRequest) -> Result<JsValue, JsValue> {
    let promise = Promise::new(&mut |done, failed| {
        request.set_onsuccess(Some(&done));
        request.set_onerror(Some(&failed));
    });
    JsFuture::from(promise).await?;
    request.result()
}

/// Waits until all that was written is there to stay.
async fn finish(work: &IdbTransaction) -> Result<(), JsValue> {
    let promise = Promise::new(&mut |done, failed| {
        work.set_oncomplete(Some(&done));
        work.set_onerror(Some(&failed));
        work.set_onabort(Some(&failed));
    });
    JsFuture::from(promise).await.map(|_| ())
}

async fn open() -> Result<IdbDatabase, JsValue> {
    let factory = page::window().indexed_db()?.ok_or("no database")?;
    let request = factory.open_with_u32(DATABASE, VERSION)?;
    let fresh = request.clone();
    let make = Closure::<dyn Fn()>::new(move || {
        let Ok(Ok(database)) = fresh.result().map(JsCast::dyn_into::<IdbDatabase>) else {
            return;
        };
        for name in [CITIES, ABOUTS] {
            // If this fails, so does the work with the store, which is told.
            let _ = database.create_object_store(name);
        }
    });
    request.set_onupgradeneeded(Some(make.as_ref().unchecked_ref()));
    let database = answer(&request).await?;
    database.dyn_into()
}

fn begin(
    database: &IdbDatabase,
    mode: IdbTransactionMode,
) -> Result<(IdbTransaction, [IdbObjectStore; 2]), JsValue> {
    let names = Array::of2(&CITIES.into(), &ABOUTS.into());
    let work = database.transaction_with_str_sequence_and_mode(&names, mode)?;
    let stores = [work.object_store(CITIES)?, work.object_store(ABOUTS)?];
    Ok((work, stores))
}

async fn put(slot: &str, city: &[u8], about: &str) -> Result<(), JsValue> {
    // Without packing it takes more room, but it works.
    let packed = through(city, "CompressionStream").await.ok();
    let bytes = Uint8Array::from(packed.as_deref().unwrap_or(city));
    let database = open().await?;
    let (work, [cities, abouts]) = begin(&database, IdbTransactionMode::Readwrite)?;
    cities.put_with_key(&bytes, &slot.into())?;
    abouts.put_with_key(&about.into(), &slot.into())?;
    let result = finish(&work).await;
    database.close();
    result
}

async fn remove(slot: &str) -> Result<(), JsValue> {
    let database = open().await?;
    let (work, stores) = begin(&database, IdbTransactionMode::Readwrite)?;
    for store in stores {
        store.delete(&slot.into())?;
    }
    let result = finish(&work).await;
    database.close();
    result
}

/// As it is kept, whether packed or not.
async fn get_kept(slot: &str) -> Result<Vec<u8>, JsValue> {
    let database = open().await?;
    let (_, [cities, _]) = begin(&database, IdbTransactionMode::Readonly)?;
    let found = answer(&cities.get(&slot.into())?).await;
    database.close();
    Ok(found?.dyn_into::<Uint8Array>()?.to_vec())
}

async fn get(slot: &str) -> Result<Vec<u8>, JsValue> {
    let bytes = get_kept(slot).await?;
    if is_packed(&bytes) {
        through(&bytes, "DecompressionStream").await
    } else {
        Ok(bytes)
    }
}

async fn list() -> Result<Vec<Kept>, JsValue> {
    let database = open().await?;
    let mut kept = Vec::new();
    for slot in SLOTS.iter().chain([&AUTOSAVE]) {
        let (_, [_, abouts]) = begin(&database, IdbTransactionMode::Readonly)?;
        let found = answer(&abouts.get(&(*slot).into())?).await?;
        if found.is_undefined() {
            continue;
        }
        let about = found.as_string().and_then(|it| About::read(&it));
        kept.push(Kept {
            slot: (*slot).to_owned(),
            about,
            when: about.map(|it| date(it.saved_ms)).unwrap_or_default(),
        });
    }
    database.close();
    Ok(kept)
}

/// The way the player writes dates.
fn date(ms: f64) -> String {
    let options = Object::new();
    for (name, value) in [("dateStyle", "medium"), ("timeStyle", "short")] {
        // Without them, the date is only longer.
        let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
    }
    let date = Date::new(&ms.into());
    String::from(date.to_locale_string("default", &options))
}

/// Reads again what is in the slots, and shows it.
pub fn refresh(app: &Shared) {
    let app = app.clone();
    spawn_local(async move {
        let found = list().await;
        if let Ok(mut state) = app.try_borrow_mut() {
            state.show_found(found);
        }
    });
}

/// A click on a button of a slot.
pub fn press(app: &Shared, slot: &str, button: &str) {
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    if state.slots.is_busy {
        return;
    }
    let Some(deed) = slots::deed(&state.slots.kept, slot, button) else {
        return;
    };
    state.reset_slots();
    match deed {
        Deed::Ask(question) => state.slots.asked = Some((slot.to_owned(), question)),
        Deed::Keep => {}
        Deed::Save => save(app, &mut state, slot),
        Deed::Load => load(app, &mut state, slot),
        Deed::Download => download(app, &mut state, slot),
        Deed::Empty => empty(app, &mut state, slot),
    }
    state.show_slots();
    focus_on(slot);
}

fn save(app: &Shared, state: &mut App, slot: &str) {
    if state.is_choosing_city() {
        page::write(NOTE, "Open a city before saving it.");
        return;
    }
    if state.is_broken {
        let text = "The slots were kept unchanged, as this city has stopped. Load another one.";
        page::write(NOTE, text);
        state.note_edit(text);
        return;
    }
    let Some(city) = state.city.save_file() else {
        page::write(NOTE, NOT_SAVED);
        state.note_edit(NOT_SAVED);
        return;
    };
    let about = About::of(&state.city, Date::now()).text();
    let done = format!("City saved in slot {slot}.");
    let (slot, moment, saved) = (slot.to_owned(), state.moment(), app.clone());
    run(app, state, async move {
        put(&slot, &city, &about).await.map_err(|_| NOT_SAVED)?;
        if let Ok(mut state) = saved.try_borrow_mut() {
            state.kept_at = moment;
        }
        Ok(done)
    });
}

/// Makes a file of what is in a slot, even if the game cannot open it.
fn download(app: &Shared, state: &mut App, slot: &str) {
    let kept = state.slots.kept.iter().find(|it| it.slot == slot);
    let tick = kept.and_then(|it| it.about).map(|it| it.tick);
    let slot = slot.to_owned();
    run(app, state, async move {
        let failed = "The city could not be downloaded.";
        let bytes = get_kept(&slot).await.map_err(|_| failed)?;
        let file = name(Source::Slot(&slot), tick, is_packed(&bytes));
        hand_over(&file, &bytes).map_err(|_| failed)?;
        Ok(format!("Downloaded as {file}."))
    });
}

fn empty(app: &Shared, state: &mut App, slot: &str) {
    let done = format!("Slot {slot} is empty.");
    let slot = slot.to_owned();
    run(app, state, async move {
        let failed = "The city could not be deleted.";
        remove(&slot).await.map(|()| done).map_err(|_| failed)
    });
}

/// Does something to a slot, and then shows what is in all of them.
fn run(
    app: &Shared,
    state: &mut App,
    work: impl Future<Output = Result<String, &'static str>> + 'static,
) {
    state.slots.is_busy = true;
    let app = app.clone();
    spawn_local(async move {
        let result = work.await;
        let found = list().await;
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        state.slots.is_busy = false;
        let text = result.as_ref().map_or_else(|it| *it, |it| it.as_str());
        page::write(NOTE, text);
        state.note_edit(text);
        state.show_found(found);
    });
}

fn load(app: &Shared, state: &mut App, slot: &str) {
    state.slots.is_busy = true;
    state.storage.forget_loads();
    let token = state.storage.load_token();
    let (app, slot) = (app.clone(), slot.to_owned());
    spawn_local(async move {
        let bytes = get(&slot).await;
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        state.slots.is_busy = false;
        if token != state.storage.load_token() {
            return;
        }
        let city = bytes
            .map_err(|_| "This save cannot be opened.".to_owned())
            .and_then(|it| City::load(&it).map_err(|it| load_error(&it)));
        match city {
            Ok(city) => {
                state.forget_weather();
                state.open_city(city);
                state.leave_menu();
                let (name, tick) = (slots::name(&slot), state.city.tick);
                state.say(&format!("{name} loaded at tick {tick}."), Mood::Good);
            }
            Err(text) => {
                page::write(NOTE, &text);
                state.note_edit(&text);
            }
        }
    });
}

/// Keeps the city now and then, if anything happened to it.
pub fn autosave(app: &Shared) {
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    if !state.is_autosave_due() {
        return;
    }
    let Some(city) = state.city.save_file() else {
        return;
    };
    let about = About::of(&state.city, Date::now()).text();
    state.slots.is_autosaving = true;
    let moment = state.moment();
    let imports = state.imports;
    let app = app.clone();
    spawn_local(async move {
        let result = put(AUTOSAVE, &city, &about).await;
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        state.slots.is_autosaving = false;
        if result.is_ok() {
            if state.imports == imports {
                state.slots.seen = moment;
            }
            state.slots.has_failed = false;
        } else if !state.slots.has_failed {
            state.slots.has_failed = true;
            state.say(NOT_AUTOSAVED, Mood::Bad);
        }
    });
}

fn button_of(slot: &str, deed: &str) -> String {
    format!(r#"{LIST} [data-slot="{slot}"][data-slot-do="{deed}"]"#)
}

/// The first button of a slot, as the one that was clicked is gone.
fn focus_on(slot: &str) {
    let keep = button_of(slot, "keep");
    if page::find::<Element>(&keep).is_some() {
        page::focus(&keep);
    } else {
        page::focus(&format!(r#"{LIST} [data-slot="{slot}"]"#));
    }
}

/// The slot of a button and what it does.
pub fn target(button: &Element) -> Option<(String, String)> {
    Some((
        button.get_attribute("data-slot")?,
        button.get_attribute("data-slot-do")?,
    ))
}

impl App {
    fn show_found(&mut self, found: Result<Vec<Kept>, JsValue>) {
        let before = page::document().active_element();
        let before = before.and_then(|it| target(&it));
        match found {
            Ok(kept) => {
                self.slots.kept = kept;
                self.show_slots();
                if let Some((slot, deed)) = before {
                    // The same button, or the next key does something else.
                    let same = button_of(&slot, &deed);
                    if page::find::<Element>(&same).is_some() {
                        page::focus(&same);
                    } else {
                        focus_on(&slot);
                    }
                }
            }
            Err(_) => {
                self.slots.kept.clear();
                page::write_html(LIST, "");
                page::write(NOTE, NO_SLOTS);
            }
        }
    }

    fn show_slots(&self) {
        let asked = self.slots.asked.as_ref();
        let asked = asked.map(|(slot, question)| (slot.as_str(), *question));
        page::write_html(LIST, &slots::html(&self.slots.kept, asked));
        let count = self.slots.kept.len();
        page::write("[data-slots-count]", &format!("Saved cities ({count})"));
    }

    /// Forgets what the player was asked and told when the menu was open before.
    pub fn reset_slots(&mut self) {
        self.slots.asked = None;
        self.opening = None;
        page::write_html(QUESTION, "");
        page::write(NOTE, "");
    }

    /// A city that was just opened needs no autosave yet.
    pub fn restart_autosave(&mut self) {
        self.slots.since = now();
        self.slots.seen = self.moment();
        self.kept_at = self.moment();
    }

    /// Changes with each tick and each edit.
    pub fn moment(&self) -> (u64, u64) {
        (self.city.tick, self.edits)
    }

    fn is_autosave_due(&mut self) -> bool {
        let moment = self.moment();
        let is_time = now() - self.slots.since >= AUTOSAVE_MS;
        if !is_time || self.is_broken || self.slots.is_autosaving {
            return false;
        }
        self.slots.since = now();
        self.slots.seen != moment
    }

    /// As if the time for it had passed, for tests.
    pub fn hurry_autosave(&mut self) {
        self.slots.since = f64::NEG_INFINITY;
    }
}
