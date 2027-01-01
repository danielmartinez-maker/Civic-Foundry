//! The bar at the top, the panels at the side and what the game tells players.

use std::collections::HashSet;

use prism_city::economy::names::LineNumber;
use prism_game::alerts;
use prism_game::alerts::{Alert, Remedy};
use prism_game::inspect::festival;
use prism_game::news::{CRASH, Muted, News};
use prism_game::panels::hud::Hud;
use prism_game::panels::{
    appeals, goals, grants, oversight, petitions, press, protests, reversals,
};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{Element, HtmlElement, HtmlSelectElement};

use crate::app::App;
use crate::{page, storage};

/// How long a message stays.
const MESSAGE_MS: i32 = 2_800;
/// Below this, a bar warns.
const LOW: f64 = 0.5;
const NEWS_COUNT: &str = "[data-news-count]";
pub const THREAD_BROKEN: &str =
    "Simulation paused after an error. Save this city now, as it may stop again.";
pub const BROKEN: &str = "Simulation paused after an error. Use Load to restore your last save.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Good,
    Bad,
}

/// What the game last told the player.
#[derive(Default)]
pub struct Messages {
    /// The timer that hides the last one.
    timer: Option<i32>,
    /// All trouble there is since the last tick or edit.
    troubles: Vec<Alert>,
    /// The names of troubles that the player knows of.
    known: HashSet<&'static str>,
    last_crash: Option<u64>,
    /// The tick up to which the player knows what goals are reached.
    goals_until: Option<u64>,
    news: News,
    muted: Muted,
    /// What the list of news shows.
    listed: Option<Vec<(String, Option<u64>)>>,
}

impl Messages {
    pub fn new(muted: Muted) -> Self {
        Self {
            muted,
            ..Self::default()
        }
    }

    pub fn news(&self) -> &News {
        &self.news
    }
}

pub fn show_message(text: &str, mood: Mood) {
    let Some(box_) = page::find::<HtmlElement>("#notification") else {
        return;
    };
    box_.set_text_content(Some(text));
    let kind = if mood == Mood::Good { "ok" } else { "error" };
    page::set_attribute(&box_, "data-kind", kind);
    page::set_class(&box_, "visible", false);
    // Makes the browser start the movement again.
    let _ = box_.offset_width();
    page::set_class(&box_, "visible", true);
}

/// Tells the player that the game itself failed. Nothing in it can be used after that, so
/// this uses only the page, and the message stays.
pub fn show_stopped() {
    if page::find::<Element>("#stopped").is_some() {
        return;
    }
    if let Some(box_) = page::find::<Element>("#notification") {
        let message = r#"<div id="stopped" class="notification visible" data-kind="error" role="alert">The game stopped after an error. Reload it to go on from your last save.</div>"#;
        // Without a place for the message there is only the console.
        let _ = box_.insert_adjacent_html("afterend", message);
    }
}

impl App {
    pub fn say(&mut self, text: &str, mood: Mood) {
        self.toast(text, mood);
        self.note_edit(text);
    }

    /// Shows a message that is already in the news, such as a standing problem.
    fn toast(&mut self, text: &str, mood: Mood) {
        show_message(text, mood);
        let window = page::window();
        if let Some(timer) = self.messages.timer.take() {
            window.clear_timeout_with_handle(timer);
        }
        let hide = Closure::once_into_js(|| {
            if let Some(box_) = page::find::<Element>("#notification") {
                page::set_class(&box_, "visible", false);
            }
        });
        let timer = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            hide.unchecked_ref(),
            MESSAGE_MS,
        );
        self.messages.timer = timer.ok();
    }

    /// Writes a result of an edit into the news, without saying it again.
    pub fn note_edit(&mut self, text: &str) {
        self.messages.news.note(self.city.tick, text);
    }

    /// Tells the player what came of an edit.
    pub fn tell(&mut self, result: Result<String, impl Into<String>>) {
        match result {
            Ok(text) => self.say(&text, Mood::Good),
            Err(text) => self.say(&text.into(), Mood::Bad),
        }
    }

    pub fn show_hud(&self) {
        let hud = Hud::of(&self.city);
        for (name, text) in &hud.values {
            for element in page::all::<Element>(&format!(r#"[data-hud="{name}"]"#)) {
                page::write_to(&element, text);
            }
        }
        if let Some(trend) = page::find::<Element>("[data-trend]") {
            let sign = if hud.is_rising { "up" } else { "down" };
            page::set_attribute(&trend, "data-sign", sign);
        }
        for (name, level) in &hud.levels {
            let selector = format!(r#"[data-meter="{name}"], [data-demand="{name}"]"#);
            let Some(bar) = page::find::<HtmlElement>(&selector) else {
                continue;
            };
            let style = bar.style();
            if style.get_property_value("--level").as_deref() == Ok(level) {
                continue;
            }
            let _ = style.set_property("--level", level);
            let is_low = level.parse::<f64>().is_ok_and(|it| it < LOW);
            let _ = bar.toggle_attribute_with_force("data-low", is_low);
        }
    }

    pub fn tell_of_crashes(&mut self) {
        // In the game, crashes in the very first tick count too.
        let known = self.messages.last_crash.unwrap_or(0);
        if let Some((tick, text)) = alerts::crash_after(&self.city, known) {
            self.messages.last_crash = Some(tick);
            if !self.messages.muted.has(CRASH) {
                self.toast(text, Mood::Bad);
            }
        }
    }

    /// Goals, grants, petitions and festivals that the page was not there for are old news.
    pub fn tell_of_goals(&mut self) {
        let tick = self.city.tick;
        let known = self.messages.goals_until.replace(tick).unwrap_or(tick);
        if let Some(text) = goals::reached_after(&self.city, known) {
            self.toast(&text, Mood::Good);
        }
        if let Some((text, is_good)) = grants::ended_after(&self.city, known) {
            self.toast(&text, if is_good { Mood::Good } else { Mood::Bad });
        }
        if let Some((text, is_good)) = petitions::ended_after(&self.city, known) {
            self.toast(&text, if is_good { Mood::Good } else { Mood::Bad });
        }
        if let Some((text, is_good)) = appeals::ended_after(&self.city, known) {
            self.toast(&text, if is_good { Mood::Good } else { Mood::Bad });
        }
        if let Some((text, is_good)) = oversight::ended_after(&self.city, known) {
            self.toast(&text, if is_good { Mood::Good } else { Mood::Bad });
        }
        if let Some((text, is_good)) = oversight::judged_after(&self.city, known) {
            self.toast(&text, if is_good { Mood::Good } else { Mood::Bad });
        }
        if let Some(text) = reversals::turned_after(&self.city, known) {
            self.toast(&text, Mood::Bad);
        }
        if let Some(text) = reversals::repealed_after(&self.city, known) {
            self.toast(&text, Mood::Bad);
        }
        if let Some((text, is_good)) = protests::ended_after(&self.city, known) {
            self.toast(&text, if is_good { Mood::Good } else { Mood::Bad });
        }
        if let Some((text, is_good)) = festival::held_after(&self.city, known) {
            self.toast(&text, if is_good { Mood::Good } else { Mood::Bad });
        }
    }

    /// Must be called after each change of the city.
    pub fn look_for_trouble(&mut self) {
        let troubles = alerts::alerts(&self.city);
        let messages = &mut self.messages;
        messages.news.update(&self.city, &troubles);
        let is_there = |name: &&str| troubles.iter().any(|it| it.name == *name);
        messages.known.retain(is_there);
        messages.troubles = troubles;
    }

    /// One trouble at a time, when nothing else is on the screen.
    pub fn tell_of_trouble(&mut self) {
        let box_ = page::find::<Element>("#notification");
        if box_.is_some_and(|it| it.class_list().contains("visible")) {
            return;
        }
        let Messages {
            troubles,
            known,
            muted,
            ..
        } = &self.messages;
        let mut heard = troubles.iter().filter(|it| !muted.has(it.name));
        let next = heard.find(|it| !known.contains(it.name));
        if let Some(Alert { name, text, .. }) = next.cloned() {
            self.messages.known.insert(name);
            self.toast(&text, Mood::Bad);
        }
    }

    /// The papers, in the panel for news.
    pub fn show_newspapers(&mut self) {
        if self.panel.as_deref() != Some("news") {
            return;
        }
        let pages = press::html(&self.city);
        // Only if there is a new issue, so that older ones stay open.
        if self.newspapers != pages {
            page::write_html("[data-newspapers]", &pages);
            self.newspapers = pages;
        }
        page::write_html("[data-press-effects]", &press::effects(&self.city));
        page::write("[data-books-status]", &press::books(&self.city));
    }

    pub fn show_news(&mut self) {
        let Messages { news, muted, .. } = &self.messages;
        let count = news.heard(muted).count();
        page::write(NEWS_COUNT, &count.to_string());
        page::set_hidden(NEWS_COUNT, count == 0);
        if self.panel.as_deref() != Some("news") {
            return;
        }
        let outline = Some(news.outline(muted));
        if self.messages.listed == outline {
            // The buttons stay, so that they can be pressed and keep the focus.
            let texts = page::all::<Element>("[data-news-text]");
            for (text, item) in texts.iter().zip(news.heard(muted)) {
                page::write_to(text, &item.text);
            }
            return;
        }
        let focused = page::document().active_element();
        let focused = focused.and_then(|it| it.get_attribute("data-news"));
        page::write_html("[data-news-list]", &news.html(muted));
        self.messages.listed = outline;
        let Some(name) = focused else { return };
        let buttons = page::all::<HtmlElement>("[data-news]");
        let same = |it: &&HtmlElement| it.get_attribute("data-news").as_ref() == Some(&name);
        if let Some(button) = buttons.iter().find(same).or_else(|| buttons.first()) {
            page::focus_quietly(button);
        } else {
            page::focus(r#"[data-dock-tab="news"]"#);
        }
    }

    /// Goes where something can be done about a piece of news.
    pub fn follow_news(&mut self, name: &str) {
        let mut news = self.messages.news.now().iter();
        let Some(item) = news.find(|it| it.name == name) else {
            return;
        };
        self.go(item.remedy);
    }

    /// Stops or starts telling the player of a kind of news.
    pub fn mute_news(&mut self, kind: &str, is_muted: bool) {
        self.messages.muted.set(kind, is_muted);
        storage::keep_muted_news(&self.messages.muted);
        self.show_news();
        // The button that was pressed is gone.
        if is_muted {
            page::focus(&format!(r#"[data-hear="{kind}"]"#));
        } else {
            page::focus(r#"[data-dock-tab="news"]"#);
        }
    }

    /// Goes to a part of a panel, a layer or a place.
    pub fn go(&mut self, to: Remedy) {
        match to {
            Remedy::Panel(panel, part) => {
                self.leave_coach_for(panel);
                self.open_panel(Some(panel));
                page::focus(&format!(r#"[data-dock-tab="{panel}"]"#));
                let part = part.and_then(|it| page::find::<Element>(&format!("[data-{it}]")));
                if let Some(part) = part {
                    part.scroll_into_view();
                }
            }
            Remedy::Layer(layer, view) => self.choose_layer(layer, view),
            Remedy::Parcels(name) => {
                let list = page::find::<HtmlSelectElement>("#urban-fabric-overlay");
                if let Some(list) = list {
                    list.set_value(name);
                    self.layer_change(&list);
                }
            }
            Remedy::Place(cell) => self.go_to_cell(cell),
            Remedy::Line(number) => {
                self.leave_coach_for("transit");
                self.open_panel(Some("transit"));
                page::focus(r#"[data-dock-tab="transit"]"#);
                let number = LineNumber::new(number);
                let line = self.city.transit().lines().get(&number);
                let stop = line.and_then(|line| line.stops.first());
                let cell = stop.and_then(|stop| self.city.transit().stops().get(stop));
                let cell = cell.map(|stop| stop.cell);
                self.show_lines(Some(number));
                if let Some(cell) = cell {
                    self.go_to_cell(cell);
                }
            }
        }
    }

    /// Centers the map on a cell and opens the Inspector.
    fn go_to_cell(&mut self, cell: usize) {
        let grid = &self.city.world.terrain().grid;
        if cell >= grid.len() {
            return;
        }
        let width = grid.width;
        let cell = (cell % width, cell / width);
        self.selected = Some(cell);
        self.look_at(cell, true);
        self.show_inspector();
    }

    pub fn forget_messages(&mut self) {
        self.messages.news = News::default();
        self.messages.known.clear();
        self.messages.last_crash = Some(self.city.tick);
        self.messages.goals_until = Some(self.city.tick);
    }

    pub fn set_speed(&mut self, speed: f64) {
        if speed > 0.0 && self.is_broken {
            self.say(BROKEN, Mood::Bad);
            return;
        }
        self.city.set_speed(speed);
        if speed > 0.0 {
            self.has_done("play");
        }
        self.show_speed();
    }

    pub fn show_speed(&self) {
        let speed = self.city.speed();
        for button in page::all::<Element>("[data-speed]") {
            let own = button.get_attribute("data-speed");
            let own = own.and_then(|it| it.parse::<f64>().ok());
            page::set_class(&button, "active", own == Some(speed));
        }
    }

    /// Opens a panel by its name, or closes the one that is open.
    pub fn open_panel(&mut self, name: Option<&str>) {
        self.panel = name.map(str::to_owned);
        page::set_hidden("[data-drawer]", name.is_none());
        for panel in page::all::<HtmlElement>("[data-dock]") {
            panel.set_hidden(panel.get_attribute("data-dock").as_deref() != name);
        }
        for tab in page::all::<Element>("[data-dock-tab]") {
            let is_open = tab.get_attribute("data-dock-tab").as_deref() == name;
            page::set_class(&tab, "active", is_open);
            page::set_attribute(&tab, "aria-expanded", &is_open.to_string());
        }
        self.show_panel();
        match name {
            Some("budget") => {
                self.show_books();
                self.taxes_opened();
            }
            Some("search") => {
                self.search();
                page::focus("#search");
            }
            _ => {}
        }
    }
}
