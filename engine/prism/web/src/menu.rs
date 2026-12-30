//! The menu, the first lessons and the guides beside the panels.

use prism_city::economy::names::LineNumber;
use prism_domain::transit::TransitMode;
use prism_game::keys;
use prism_game::panels::escape;
use wasm_bindgen::JsCast;
use web_sys::{
    Element, HtmlButtonElement, HtmlDetailsElement, HtmlDialogElement, HtmlElement,
    ScrollIntoViewOptions, ScrollLogicalPosition,
};

use crate::app::App;
use crate::page;
use crate::storage;
use crate::transit::chosen_line;

const GUIDE: &str = ".city-guide:not(.panel-guide)";
const COACH: &str = ".panel-guide";
const MENU: &str = "#city-menu";
const DRAFT_RATE: &str = "[data-draft-tax=residential]";
const APPLY_RATES: &str = r#"[data-action="apply-tax-scenario"]"#;

struct Lesson {
    /// What the player does to finish it.
    goal: &'static str,
    title: &'static str,
    text: &'static str,
    button: &'static str,
}

const LESSONS: [Lesson; 6] = [
    Lesson {
        goal: "inspect",
        title: "Explore a block",
        text: "Right-drag to pan and scroll to zoom. Click land beside a road and read the Inspector. Look for a dry, empty site.",
        button: "Select Inspect",
    },
    Lesson {
        goal: "zone-residential",
        title: "Make room for homes",
        text: "Choose Residential zone and drag over a few empty cells beside a road. Leave space for utilities. Zoning sets aside land. Homes grow over time.",
        button: "Select Residential zone",
    },
    Lesson {
        goal: "power",
        title: "Supply electricity",
        text: "Choose Power plant and click an empty site beside a connected road. Construction costs money. Watch Treasury as you build.",
        button: "Select Power plant",
    },
    Lesson {
        goal: "water",
        title: "Supply water",
        text: "Place Water works on another empty roadside site. If placement fails, check the message and try a different block.",
        button: "Select Water works",
    },
    Lesson {
        goal: "play",
        title: "Let the city grow",
        text: "Start time at 1×. Watch Citizens and Treasury. If homes stay empty, inspect the site for access and utility problems. Space toggles pause with the map focused.",
        button: "Play at 1×",
    },
    Lesson {
        goal: "finish",
        title: "Plan your next block",
        text: "Use Zones to add shops and jobs near roads. R, C and I show demand for homes, commerce and industry. Save before leaving. Save replaces the city that you saved with it before. The menu has slots for more cities.",
        button: "Select Inspect",
    },
];

/// What a guide beside a panel is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Transit,
    Budget,
}

impl Topic {
    fn panel(self) -> &'static str {
        match self {
            Self::Transit => "transit",
            Self::Budget => "budget",
        }
    }
}

/// Where the player is in the lessons.
#[derive(Default)]
pub struct Guide {
    /// The lesson that shows.
    lesson: Option<usize>,
    coach: Option<Topic>,
}

/// One step of a guide beside a panel.
struct Advice {
    title: String,
    text: &'static str,
    button: &'static str,
    /// What the button shows. `None` for the tool for stops.
    target: Option<&'static str>,
}

fn part(root: &str, selector: &str, text: &str) {
    page::write(&format!("{root} {selector}"), text);
}

fn close_menu() {
    if let Some(menu) = page::find::<HtmlDialogElement>(MENU) {
        menu.close();
    }
}

pub fn is_menu_open() -> bool {
    page::find::<HtmlDialogElement>(MENU).is_some_and(|it| it.open())
}

/// Writes all keys into their window, once.
fn write_keys() -> Option<HtmlDialogElement> {
    let window = page::find::<HtmlDialogElement>("#keys")?;
    let list = page::find::<Element>("[data-keys]")?;
    if list.child_element_count() == 0 {
        let mut html = String::new();
        for section in keys::list() {
            html += &format!("<section><h3>{}</h3><dl>", escape(section.title));
            for (key, does) in section.keys {
                let (key, does) = (escape(&key), escape(does));
                html += &format!("<div><dt><kbd>{key}</kbd></dt><dd>{does}</dd></div>");
            }
            html += "</dl></section>";
        }
        list.set_inner_html(&html);
    }
    Some(window)
}

fn focus_map() {
    page::focus("#world");
}

impl App {
    pub fn open_menu(&mut self, is_first: bool) {
        self.reset_slots();
        let has_city = self.storage.has_city();
        let load = r#"#city-menu [data-do="load-saved"]"#;
        page::set_disabled(load, !has_city);
        page::set_hidden(
            r#"#city-menu [data-do="recover-saved"]"#,
            !self.storage.can_recover(),
        );
        page::set_hidden("[data-menu-level]", !is_first);
        self.show_difficulty();
        for start in ["play-living", "play-valley"] {
            page::set_hidden(&format!(r#"#city-menu [data-do="{start}"]"#), !is_first);
        }
        let intro = if is_first {
            "Build from starter roads, explore a populated city that is already moving, or settle a river valley below a high ridge."
        } else {
            "Time is paused. The tutorial uses your current city and keeps your changes."
        };
        page::write("#city-menu [data-intro]", intro);
        let note = if has_city {
            "Loading replaces unsaved progress. Save replaces the previous city. The slots below keep more."
        } else {
            "Save in the top bar keeps your progress, and so do the slots below."
        };
        page::write("#city-menu small", note);
        let play = r#"#city-menu [data-do="play"]"#;
        let tour = r#"#city-menu [data-do="tutorial"]"#;
        page::write(
            play,
            if is_first {
                "Play starter city"
            } else {
                "Resume city"
            },
        );
        let label = if self.guide.lesson.is_none() {
            "Start tutorial"
        } else {
            "Restart tutorial"
        };
        page::write(tour, label);
        if let Some(menu) = page::find::<HtmlDialogElement>(MENU) {
            // Fails if it is open already.
            let _ = menu.show_modal();
        }
        page::focus(match (is_first, has_city) {
            (true, true) => load,
            (true, false) => tour,
            (false, _) => play,
        });
    }

    /// The starter is only a preview until the player starts or loads a city.
    pub fn is_choosing_city(&self) -> bool {
        !self.has_started_city
    }

    /// Playing or dismissing the startup chooser is an explicit choice of the starter.
    pub fn start_preview_city(&mut self) {
        if !self.has_started_city {
            self.storage.forget_loads();
            self.reset_slots();
            self.has_started_city = true;
        }
    }

    /// Shows what all keys do. Esc closes it, too.
    pub fn show_keys(&self) {
        if let Some(window) = write_keys() {
            // Fails if it is open already.
            let _ = window.show_modal();
        }
    }

    /// What the buttons of the menu, the lessons and the page around the map do.
    pub fn do_action(&mut self, name: &str) {
        match name {
            "menu" => self.open_menu(false),
            "keys" => self.show_keys(),
            "close-keys" => {
                if let Some(window) = page::find::<HtmlDialogElement>("#keys") {
                    window.close();
                }
            }
            "close-panel" => {
                let panel = self.panel.take();
                self.open_panel(None);
                let panel = panel.unwrap_or_default();
                page::focus(&format!(r#"[data-dock-tab="{panel}"]"#));
            }
            "clear-layer" => self.clear_layer(),
            "undo" => {
                self.undo_edit();
                if self.undo.offer(self.city.tick).is_none() {
                    // The button cannot keep the focus.
                    focus_map();
                }
            }
            "redo" => {
                self.redo_edit();
                if self.undo.offer_redo(self.city.tick).is_none() {
                    focus_map();
                }
            }
            "tutorial" => {
                self.start_preview_city();
                close_menu();
                self.hide_coach();
                self.open_panel(None);
                self.set_speed(0.0);
                self.pick_tool("inspect");
                self.show_lesson(Some(0));
                page::focus(&format!(r#"{GUIDE} [data-do="lesson"]"#));
            }
            "play-living" => {
                if self.start_living() {
                    close_menu();
                    focus_map();
                } else {
                    let text = "Could not prepare the populated city. Try the starter city or load a save.";
                    page::write("#city-menu small", text);
                }
            }
            "play-valley" => {
                if self.start_valley() {
                    close_menu();
                    focus_map();
                } else {
                    let text =
                        "Could not prepare Mountain Valley. Try the starter city or load a save.";
                    page::write("#city-menu small", text);
                }
            }
            "play" => {
                self.start_preview_city();
                close_menu();
                focus_map();
            }
            "lesson" => self.help_with_lesson(),
            "lesson-back" => {
                let lesson = self.guide.lesson.and_then(|it| it.checked_sub(1));
                if lesson.is_some() {
                    self.show_lesson(lesson);
                }
            }
            "lesson-next" => {
                let next = self.guide.lesson.map(|it| it + 1);
                self.show_lesson(next.filter(|&it| it < LESSONS.len()));
                if self.guide.lesson.is_none() {
                    focus_map();
                }
            }
            "lesson-end" => {
                self.show_lesson(None);
                focus_map();
            }
            "coach-transit" => self.start_coach(Topic::Transit),
            "coach-budget" => self.start_coach(Topic::Budget),
            "coach" => self.help_with_panel(),
            "coach-end" => {
                self.stop_coach();
                focus_map();
            }
            _ => {}
        }
    }

    /// Closes the menu for a city that loads.
    pub fn leave_menu(&self) {
        close_menu();
        focus_map();
    }

    fn show_lesson(&mut self, lesson: Option<usize>) {
        self.guide.lesson = lesson;
        page::set_hidden(GUIDE, lesson.is_none());
        let Some(at) = lesson else { return };
        let lesson = &LESSONS[at];
        let count = LESSONS.len();
        let label = format!("First city · {} of {count}", at + 1);
        part(GUIDE, ".guide-label", &label);
        part(GUIDE, "h2", lesson.title);
        part(GUIDE, "p", lesson.text);
        part(GUIDE, r#"[data-do="lesson"]"#, lesson.button);
        let back = format!(r#"{GUIDE} [data-do="lesson-back"]"#);
        page::set_disabled(&back, at == 0);
        let next = if at + 1 == count { "Finish" } else { "Next" };
        part(GUIDE, r#"[data-do="lesson-next"]"#, next);
    }

    fn help_with_lesson(&mut self) {
        let Some(at) = self.guide.lesson else { return };
        match LESSONS[at].goal {
            "play" => {
                self.pick_tool("inspect");
                self.set_speed(1.0);
            }
            "finish" | "inspect" => self.pick_tool("inspect"),
            tool => {
                let tile = page::find::<Element>(&format!(r#"[data-tool="{tool}"]"#));
                let group = tile.and_then(|it| it.get_attribute("data-group"));
                self.filter_tools(&group.unwrap_or_default());
                self.pick_tool(tool);
            }
        }
        focus_map();
    }

    /// When the player did something that a lesson may wait for.
    pub fn has_done(&mut self, what: &str) {
        let is_new_city = what == "city-changed";
        if is_new_city || what == "inspect" {
            self.hide_coach();
        }
        let Some(at) = self.guide.lesson else { return };
        if is_new_city {
            self.show_lesson(None);
        } else if LESSONS[at].goal == what {
            self.show_lesson(Some(at + 1));
        }
    }

    /// Shows the tools of a group only. All if it has no name.
    pub fn filter_tools(&mut self, name: &str) {
        let mut hides_active = false;
        for group in page::all::<HtmlElement>(".tool-group") {
            let own = group.get_attribute("data-group").unwrap_or_default();
            let is_hidden = !name.is_empty() && own != name && own != "inspect";
            group.set_hidden(is_hidden);
            hides_active |= is_hidden && page::find_in::<Element>(&group, ".active").is_some();
        }
        for choice in page::all::<Element>("[data-filter]") {
            let is_own = choice.get_attribute("data-filter").as_deref() == Some(name);
            page::set_attribute(&choice, "aria-pressed", &is_own.to_string());
        }
        if let Some(bar) = page::find::<Element>(".build-bar") {
            page::set_class(&bar, "filtered", !name.is_empty());
        }
        if hides_active {
            self.pick_tool("inspect");
        }
    }

    /// The keyboard can pick a tool that a filter hides.
    pub fn show_tool_group(&mut self, group: &str) {
        if page::find::<Element>(".tool-group[hidden] .active").is_some() {
            let is_alone = group == "inspect" || group == "demolish";
            self.filter_tools(if is_alone { "" } else { group });
        }
        if group == "inspect" {
            crate::layers::disclose("inspector-content", true);
        }
    }

    fn start_coach(&mut self, topic: Topic) {
        close_menu();
        self.show_lesson(None);
        self.set_speed(0.0);
        self.pick_tool("inspect");
        self.guide.coach = Some(topic);
        page::set_hidden(COACH, false);
        let label = match topic {
            Topic::Transit => "Bus route",
            Topic::Budget => "City budget",
        };
        part(COACH, ".guide-label", label);
        if topic == Topic::Budget {
            self.reveal(topic, DRAFT_RATE);
        } else {
            if self.panel.as_deref() != Some("transit") {
                self.open_panel(None);
            }
            page::focus(&format!(r#"{COACH} [data-do="coach"]"#));
        }
        self.show_coach();
    }

    fn hide_coach(&mut self) {
        self.guide.coach = None;
        page::set_hidden(COACH, true);
    }

    fn stop_coach(&mut self) {
        self.hide_coach();
        if self.tool.id == "transit-stop" {
            self.pick_tool("inspect");
        }
    }

    /// A guide ends when the player goes to another panel.
    pub fn leave_coach_for(&mut self, panel: &str) {
        if self.guide.coach.is_some_and(|it| it.panel() != panel) {
            self.stop_coach();
        }
    }

    pub fn show_coach(&self) {
        let Some(topic) = self.guide.coach else {
            return;
        };
        let advice = self.advice(topic);
        part(COACH, "h2", &advice.title);
        part(COACH, "p", advice.text);
        part(COACH, r#"[data-do="coach"]"#, advice.button);
    }

    fn help_with_panel(&mut self) {
        let Some(topic) = self.guide.coach else {
            return;
        };
        if let Some(target) = self.advice(topic).target {
            self.reveal(topic, target);
        } else {
            self.open_panel(None);
            self.filter_tools("transit");
            self.pick_tool("transit-stop");
            focus_map();
        }
    }

    fn reveal(&mut self, topic: Topic, selector: &str) {
        if self.panel.as_deref() != Some(topic.panel()) {
            self.open_panel(Some(topic.panel()));
        }
        if topic == Topic::Budget {
            let details = page::find::<HtmlDetailsElement>("[data-tax-scenario]");
            if let Some(details) = details.filter(|it| !it.open()) {
                details.set_open(true);
                self.reset_taxes("");
                // The browser also tells of this, after the player may have typed.
                self.has_opened_taxes = true;
            }
        } else if self.tool.id == "transit-stop" {
            self.pick_tool("inspect");
        }
        if let Some(target) = page::find::<HtmlElement>(selector) {
            page::focus_quietly(&target);
            let options = ScrollIntoViewOptions::new();
            options.set_block(ScrollLogicalPosition::Center);
            options.set_inline(ScrollLogicalPosition::Nearest);
            target.scroll_into_view_with_scroll_into_view_options(&options);
        }
    }

    fn advice(&self, topic: Topic) -> Advice {
        let new = |title: &str, text, button, target| Advice {
            title: title.to_owned(),
            text,
            button,
            target,
        };
        if topic == Topic::Budget {
            let apply = page::find::<HtmlButtonElement>(APPLY_RATES);
            if apply.is_none_or(|it| it.disabled()) {
                return new(
                    "Try a draft rate",
                    "Change a draft rate between 0% and 25%, then choose Compare rates. The Tax rates fields above the draft change live policy.",
                    "Show draft rates",
                    Some(DRAFT_RATE),
                );
            }
            return new(
                "Review the comparison",
                "Compare Current and Draft on occupied properties. Empty zones contribute nothing. Reset draft discards the proposal. Apply all rates changes policy, with no immediate cash payment.",
                "Show results",
                Some("[data-tax-scenario-summary]"),
            );
        }
        let stops = self.surface_stops();
        if stops < 2 {
            return new(
                &format!("Place stops · {stops} of 2"),
                "Click two different empty sites beside roads, ideally near homes and jobs. Each stop costs money. If a site is rejected, try another roadside tile.",
                "Select Transit stop",
                None,
            );
        }
        let lines = self.city.transit().lines();
        let line = chosen_line().and_then(|it: LineNumber| lines.get(&it));
        let Some(line) = line.filter(|it| it.mode == TransitMode::Bus) else {
            return new(
                "Choose a bus line",
                "Set Mode to Bus, name your line and choose Create line. You can also select an existing bus line under Route.",
                "Show line controls",
                Some("[data-transit-mode]"),
            );
        };
        if line.stops.len() < 2 {
            return new(
                "Connect the stops",
                "Choose different stops for From and To, then select Set initial route. Use the coordinates to tell stops apart.",
                "Show route controls",
                Some("[data-transit-origin]"),
            );
        }
        if !line.is_enabled || line.ledger.fleet_limit == 0 {
            return new(
                "Put buses in service",
                "Headway is the time between departures in ticks. Set Fleet to at least 1, check Line running and choose Apply service settings. Each bus adds operating costs.",
                "Show service settings",
                Some("[data-transit-headway]"),
            );
        }
        new(
            "Service enabled",
            "Start time at 1× and check Operations for active vehicles and waiting passengers. An enabled line still needs travel demand to attract riders.",
            "Show operations",
            Some("[data-transit-operations]"),
        )
    }
}

/// Gives players an example of ground that the game can read.
pub fn download_example() -> Result<(), wasm_bindgen::JsValue> {
    let link: web_sys::HtmlAnchorElement = page::document().create_element("a")?.unchecked_into();
    let text = storage::example_ground();
    let address = js_sys::encode_uri_component(&text);
    link.set_href(&format!("data:application/json;charset=utf-8,{address}"));
    link.set_download("civic-foundry-terrain-example.json");
    link.click();
    Ok(())
}
