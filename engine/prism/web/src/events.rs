//! Sends what players do on the page to the game. The page changes all the time, so its
//! root listens for all of it.

use js_sys::Uint8Array;
use js_sys::futures::{JsFuture, spawn_local};
use prism_city::definitions::EXAMPLE;
use prism_game::panels::mods::EXAMPLE_NAME;
use prism_game::reading::{Contrast, Size};
use prism_game::scene::palette::Colors;
use prism_game::sound::Group;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    AddEventListenerOptions, Element, Event, EventTarget, HtmlDetailsElement, HtmlInputElement,
    HtmlSelectElement, KeyboardEvent, MouseEvent, WheelEvent,
};

use crate::app::{App, Shared};
use crate::hud::Mood;
use crate::layers;
use crate::menu;
use crate::page;
use crate::save_files;
use crate::slots;
use crate::solid;
use crate::storage;

const INSPECTOR: &str = "#inspector-content";
/// The largest file with ground that the game reads.
const LARGEST_RASTER: f64 = 1_048_576.0;

fn listen<E: FromWasmAbi + 'static>(
    target: &EventTarget,
    name: &str,
    options: &AddEventListenerOptions,
    act: impl Fn(E) + 'static,
) -> Result<(), JsValue> {
    let act = Closure::<dyn Fn(E)>::new(act).into_js_value();
    target.add_event_listener_with_callback_and_add_event_listener_options(
        name,
        act.unchecked_ref(),
        options,
    )
}

/// Calls `act` with the game and the event.
fn on<E: JsCast + 'static>(
    app: &Shared,
    target: &EventTarget,
    name: &str,
    act: impl Fn(&mut App, &E) + 'static,
) -> Result<(), JsValue> {
    let app = app.clone();
    let options = AddEventListenerOptions::new();
    options.set_passive(false);
    // Toggles and changes of the focus reach the root only this way.
    options.set_capture(name == "toggle");
    listen(target, name, &options, move |event: Event| {
        // Browsers and extensions also send plain events with these names. Reading a key
        // from one would fail while the game is borrowed, and nothing could use it again.
        let Some(event) = event.dyn_ref::<E>() else {
            return;
        };
        // The game itself moves the focus and clicks while it works.
        if let Ok(mut app) = app.try_borrow_mut() {
            act(&mut app, event);
        }
    })
}

fn element_of(event: &Event) -> Option<Element> {
    event.target()?.dyn_into().ok()
}

pub fn wire(app: &Shared) -> Result<(), JsValue> {
    let canvas = app.borrow().canvas.clone();
    let menu: Element = page::find("#city-menu").ok_or("no city chooser")?;
    on(app, &menu, "cancel", |app: &mut App, _: &Event| {
        app.start_preview_city()
    })?;
    on(app, &canvas, "pointerdown", App::pointer_down)?;
    on(app, &canvas, "pointermove", App::pointer_move)?;
    on(app, &canvas, "pointerleave", App::pointer_left)?;
    on(app, &canvas, "pointerup", App::pointer_up)?;
    on(app, &canvas, "pointercancel", App::pointer_lost)?;
    on(app, &canvas, "lostpointercapture", App::pointer_lost)?;
    on(
        app,
        &canvas,
        "wheel",
        |app: &mut App, event: &WheelEvent| {
            app.wheel(event);
        },
    )?;
    on(app, &canvas, "contextmenu", |_: &mut App, event: &Event| {
        event.prevent_default();
    })?;
    let keys = |app: &mut App, event: &KeyboardEvent| {
        let target = element_of(event);
        // A held activation key must not answer a second slot question.
        if event.repeat()
            && matches!(event.key().as_str(), "Enter" | " ")
            && target
                .as_ref()
                .is_some_and(|it| it.has_attribute("data-slot-do"))
        {
            event.prevent_default();
            return;
        }
        let dialog = target
            .as_ref()
            .and_then(|it| page::closest::<Element>(it, "dialog"));
        if dialog.is_none() {
            app.key_down(event, target.as_ref());
        }
    };
    on(app, &page::window(), "keydown", keys)?;
    let saved = app.clone();
    let options = AddEventListenerOptions::new();
    listen(
        &page::window(),
        "keydown",
        &options,
        move |event: KeyboardEvent| {
            let is_command = (event.ctrl_key() || event.meta_key()) && !event.alt_key();
            if is_command && !event.shift_key() && event.key().eq_ignore_ascii_case("s") {
                // Not the page of the browser.
                event.prevent_default();
                if !event.repeat() {
                    storage::save(&saved);
                }
            }
        },
    )?;

    for name in ["pointerup", "keydown"] {
        on(app, &page::window(), name, |app: &mut App, _: &Event| {
            app.sound.wake();
        })?;
    }
    on(
        app,
        &page::document(),
        "visibilitychange",
        |app: &mut App, _: &Event| {
            app.sound.follow_page();
        },
    )?;

    on(
        app,
        &page::window(),
        "resize",
        |app: &mut App, _: &Event| {
            app.reading.show();
        },
    )?;

    let root: Element = page::find("#app").ok_or("no place for the game")?;
    let clicked = app.clone();
    let options = AddEventListenerOptions::new();
    listen(&root, "click", &options, move |event: MouseEvent| {
        click(&clicked, &event);
    })?;
    on(app, &root, "change", |app: &mut App, event: &Event| {
        if let Some(control) = element_of(event) {
            change(app, &control);
        }
    })?;
    let picked = app.clone();
    listen(&root, "change", &options, move |event: Event| {
        if let Some(field) = element_of(&event).filter(|it| it.id() == "local-terrain-raster") {
            read_ground(&picked, &field);
        }
        if let Some(field) = element_of(&event).filter(|it| it.id() == "city-file") {
            save_files::read(&picked, &field);
        }
        if let Some(field) = element_of(&event).filter(|it| it.id() == "mod-file") {
            save_files::read_mod(&picked, field);
        }
    })?;
    on(app, &root, "input", |app: &mut App, event: &Event| {
        if let Some(field) = element_of(event) {
            input(app, &field);
        }
    })?;
    on(app, &root, "submit", |app: &mut App, event: &Event| {
        event.prevent_default();
        let Some(form) = element_of(event) else {
            return;
        };
        if form.has_attribute("data-tax-scenario-form") {
            app.taxes_submitted();
        } else if !app.weather_submit(&form) {
            app.choose(&form, |app| app.inspector_submit(&form));
        }
    })?;
    on(app, &root, "toggle", |app: &mut App, event: &Event| {
        let details = element_of(event).and_then(|it| it.dyn_into().ok());
        let Some(details): Option<HtmlDetailsElement> = details.filter(HtmlDetailsElement::open)
        else {
            return;
        };
        if details.has_attribute("data-tax-scenario") {
            if !std::mem::take(&mut app.has_opened_taxes) {
                app.taxes_opened();
            }
        } else if details.has_attribute("data-crew-dispatch") {
            app.show_crew_dispatch();
        } else {
            app.inspector_opened(&details);
        }
    })
}

fn click(app: &Shared, event: &MouseEvent) {
    const BUTTONS: &str = "button, a[href]";
    let target = element_of(event);
    let button = target.and_then(|it| page::closest::<Element>(&it, BUTTONS));
    let Some(button) = button else { return };
    let action = button.get_attribute("data-action").unwrap_or_default();
    match action.as_str() {
        "save" => return storage::save(app),
        "load" => return storage::load(app),
        "download-city" => return save_files::download(app),
        "backup-quicksave" => return crate::quicksave_backup::download(),
        "download-recording" => return save_files::download_recording(app),
        "choose-city-file" => return save_files::choose(save_files::CITY_FIELD),
        "choose-mod-file" => return save_files::choose(save_files::MOD_FIELD),
        "download-example-mod" => {
            if save_files::hand_over(EXAMPLE_NAME, EXAMPLE.as_bytes()).is_err()
                && let Ok(mut app) = app.try_borrow_mut()
            {
                app.say("The example could not be downloaded.", Mood::Bad);
            }
            return;
        }
        "download-terrain-example" => {
            if let Err(error) = menu::download_example() {
                web_sys::console::error_1(&error);
            }
            return;
        }
        _ => {}
    }
    if button.get_attribute("data-do").as_deref() == Some("solid") {
        solid::toggle(app);
        // Keys are for the map again, but those who use only them stay at the button.
        if event.detail() > 0 {
            page::focus("#world");
        }
        return;
    }
    if let Some(answer) = button.get_attribute("data-file-do") {
        return save_files::answer(app, &answer);
    }
    if let Some((slot, deed)) = slots::target(&button) {
        return slots::press(app, &slot, &deed);
    }
    if button.get_attribute("data-do").as_deref() == Some("menu") {
        slots::refresh(app);
    }
    if button.get_attribute("data-do").as_deref() == Some("recover-saved") {
        if let Ok(state) = app.try_borrow() {
            state.leave_menu();
        }
        return storage::recover(app);
    }
    if button.get_attribute("data-do").as_deref() == Some("load-saved") {
        if let Ok(state) = app.try_borrow() {
            state.leave_menu();
        }
        return storage::load(app);
    }
    if let Ok(mut state) = app.try_borrow_mut() {
        press(&mut state, &button, &action, event.detail() == 0);
    }
}

/// `is_key` if the player used the keyboard.
fn press(app: &mut App, button: &Element, action: &str, is_key: bool) {
    let get = |name| button.get_attribute(name);
    if let Some(name) = get("data-do") {
        app.do_action(&name);
    } else if button.class_list().contains("disclosure") {
        layers::toggle(button);
    } else if let Some(number) = get("data-remove-note") {
        app.choose(button, |app| app.remove_note(&number));
    } else if let Some(name) = get("data-filter") {
        app.filter_tools(&name);
    } else if let Some(name) = get("data-dock-tab") {
        app.leave_coach_for(&name);
        let is_open = app.panel.as_deref() == Some(&*name);
        app.open_panel((!is_open).then_some(&*name));
    } else if let Some(name) = get("data-news") {
        app.follow_news(&name);
    } else if let Some(kind) = get("data-mute") {
        app.mute_news(&kind, true);
    } else if let Some(kind) = get("data-hear") {
        app.mute_news(&kind, false);
    } else if action == "sample-mortgage-runoff" {
        page::write_html(
            "[data-mortgage-runoff-result]",
            &prism_game::panels::mortgage_runoff::html(&app.city),
        );
    } else if action == "sample-business-network" {
        page::write_html(
            "[data-business-network-result]",
            &prism_game::panels::business_network::html(&app.city),
        );
    } else if let Some(page) = get("data-commission-page").and_then(|it| it.parse().ok()) {
        let html = prism_game::panels::commissioning::html(&app.city, page);
        page::write_html("#commissioning-report", &html);
        page::focus("[data-commission-heading]");
    } else if let Some(at) = get("data-found").and_then(|it| it.parse().ok()) {
        app.go_to_found(at);
    } else if let Some(name) = get("data-tool") {
        app.pick_tool(&name);
        if is_key {
            app.tool_button = button.clone().dyn_into().ok();
            page::focus_quietly(&app.canvas);
        }
    } else if let Some(speed) = get("data-speed") {
        app.set_speed(speed.parse().unwrap_or(0.0));
    } else if let Some(kind) = get("data-find") {
        app.find_traveler(&kind);
    } else if let Some(comparison) = get("data-use-selection") {
        app.use_selection(&comparison);
    } else if let Some(action) = get("data-ruler-action") {
        app.ruler_click(&action);
    } else if page::closest::<Element>(button, INSPECTOR).is_some() {
        app.choose(button, |app| app.inspector_click(button));
    } else if page::closest::<Element>(button, "[data-service-reach-audit]").is_some() {
        app.inspect_service_reach(button);
    } else if page::closest::<Element>(button, "[data-road-access-audit]").is_some() {
        if let Some(gateway) = get("data-commuting-gate").and_then(|it| it.parse().ok()) {
            let html = prism_game::panels::budget::commuting_shed(&app.city, gateway);
            page::write_html("[data-commuting-shed-result]", &html);
            page::focus("[data-commuting-heading]");
            return;
        }
        let cell = [get("data-x"), get("data-y")].map(|it| it?.parse().ok());
        if let [Some(x), Some(y)] = cell {
            app.look_at((x, y), true);
        }
    } else if action == "rotate-left" || action == "rotate-right" {
        app.turn_map(action == "rotate-right");
    } else if action == "outside-road" {
        app.look_at_connection();
    } else {
        let name = get("data-testid").unwrap_or_default();
        app.choose(button, |app| {
            let _ = app.transit_click(action)
                || app.bond_click(button, action)
                || app.budget_click(action)
                || app.city_click(action)
                || app.housing_click(&name, action);
        });
    }
}

fn change(app: &mut App, control: &Element) {
    if page::closest::<Element>(control, INSPECTOR).is_some() {
        app.choose(control, |app| app.inspector_change(control));
        return;
    }
    if let Some(list) = control.dyn_ref::<HtmlSelectElement>() {
        if list.id() == "gamepad-navigation" {
            app.choose_gamepad_navigation(list.value() == "on");
            return;
        }
        if list.id() == "binding-language" {
            app.choose_binding_language(&list.value());
            return;
        }
        if list.id() == "binding-action" {
            app.show_current_binding();
            return;
        }
        if list.id() == "daylight" {
            app.is_always_day = list.value() == storage::ALWAYS_DAY;
            storage::keep_daylight(app.is_always_day);
            return;
        }
        if list.id() == "volume" {
            app.choose_volume(&list.value());
            return;
        }
        if list.id() == "sound-captions" {
            app.show_sound_captions(list.value() == storage::SHOWN);
            return;
        }
        let group = list.get_attribute("data-sound-group");
        if let Some(group) = group.and_then(|it| Group::of_id(&it)) {
            app.choose_sound_level(group, &list.value());
            return;
        }
        if list.id() == "tutorial-language" {
            app.choose_tutorial_language(&list.value());
            return;
        }
        if list.id() == "text-size" {
            app.reading.size = Size::of_id(&list.value()).unwrap_or_default();
            storage::keep_text_size(app.reading.size);
            app.reading.show();
            return;
        }
        if list.id() == "contrast" {
            app.reading.contrast = Contrast::chosen(Some(&list.value()), false);
            storage::keep_contrast(app.reading.contrast);
            app.reading.show();
            return;
        }
        if list.id() == "layer-colors" {
            app.colors = match list.value().as_str() {
                storage::CLEAR_COLORS => Colors::Clear,
                _ => Colors::Usual,
            };
            storage::keep_colors(app.colors);
            app.show_legend();
            return;
        }
        if list.has_attribute("data-mortgage-case") {
            app.show_mortgage_collateral();
            return;
        }
        if app.layer_change(list) {
            return;
        }
        if list.has_attribute("data-difficulty") {
            app.show_difficulty();
            if app.is_choosing_city() {
                app.begin_starter();
            }
            return;
        }
        if list.has_attribute("data-referendum-question") {
            app.show_referendum();
            return;
        }
        if list.has_attribute("data-campaign-topic") {
            app.show_campaign();
            return;
        }
        if list.has_attribute("data-transit-line") {
            app.show_line();
            return;
        }
    }
    app.choose(control, |app| {
        app.setting_changed(control);
    });
}

fn input(app: &mut App, field: &Element) {
    if field.id() == "search" {
        app.search();
        return;
    }
    let Some(form) = page::closest::<Element>(field, "form") else {
        return;
    };
    if form.has_attribute("data-tax-scenario-form") {
        app.taxes_typed();
    } else if form.has_attribute("data-terrain-sculpt-form") {
        app.quote_dig(&form);
    } else {
        app.weather_typed(&form);
    }
}

/// Reads the file with ground that the player chose.
fn read_ground(app: &Shared, field: &Element) {
    let Ok(mut state) = app.try_borrow_mut() else {
        return;
    };
    state.imports += 1;
    let own = state.imports;
    let files = field
        .dyn_ref::<HtmlInputElement>()
        .and_then(HtmlInputElement::files);
    let Some(file) = files.and_then(|it| it.item(0)) else {
        state.set_raster(None, "");
        return;
    };
    if file.size() > LARGEST_RASTER {
        state.set_raster(None, "Terrain raster exceeds the 1 MiB size limit.");
        return;
    }
    state.set_raster(None, "Checking the local raster…");
    drop(state);
    let app = app.clone();
    spawn_local(async move {
        let bytes = JsFuture::from(file.array_buffer()).await;
        let Ok(mut state) = app.try_borrow_mut() else {
            return;
        };
        if own != state.imports {
            return;
        }
        match bytes {
            Ok(bytes) => state.read_raster(&Uint8Array::new(&bytes).to_vec()),
            Err(_) => state.set_raster(None, "Could not read the terrain raster."),
        }
    });
}
