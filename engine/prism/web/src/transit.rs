//! The panel for public transport.

use prism_city::economy::names::{LineNumber, StopNumber, VehicleNumber};
use prism_domain::transit::TransitMode;
use prism_game::inspect::transit as inspect;
use prism_game::panels::lines::{self, Form, Settings};
use prism_game::panels::transit::{fare_settlement, operations_html};
use web_sys::{Element, HtmlInputElement};

use crate::app::App;
use crate::hud::Mood;
use crate::page;

const LINE: &str = "[data-transit-line]";
const VEHICLE: &str = "[data-transit-vehicle]";
const FROM: &str = "[data-transit-origin]";
const TO: &str = "[data-transit-destination]";
const ADD: &str = "[data-transit-append-stop]";
const REMOVE: &str = "[data-transit-remove-stop]";
const HEADWAY: &str = "[data-transit-headway]";
const FARE: &str = "[data-transit-fare]";
const FLEET: &str = "[data-transit-fleet]";
const ENABLED: &str = "[data-transit-enabled]";
const CONNECTION_HOLD: &str = "[data-transit-connection-hold]";

fn mode(name: &str) -> TransitMode {
    match name {
        "brt" => TransitMode::Brt,
        "tram" => TransitMode::Tram,
        "metro" => TransitMode::Metro,
        _ => TransitMode::Bus,
    }
}

/// The line that the panel is about.
pub fn chosen_line() -> Option<LineNumber> {
    LineNumber::read(&page::value(LINE))
}

impl App {
    /// Shows the lines, and this one in detail or else the one that was shown.
    pub fn show_lines(&mut self, line: Option<LineNumber>) {
        let line = line.or_else(chosen_line);
        page::write_html(LINE, &lines::choices(&self.city));
        if let Some(line) = line.filter(|it| self.city.transit().lines().contains_key(it)) {
            page::set_value(LINE, &line.to_string());
        }
        self.show_line();
    }

    /// Shows what the player chose in the list of lines.
    pub fn show_line(&mut self) {
        if let Some(button) = page::find::<Element>(r#"[data-testid="integrated-fares-toggle"]"#) {
            let value = if self.city.transit().integrated_fares() {
                "true"
            } else {
                "false"
            };
            page::set_attribute(&button, "aria-pressed", value);
        }
        let form = Form::of(&self.city, chosen_line());
        for (list, chosen) in [(FROM, &form.first), (TO, &form.last)] {
            page::write_html(list, &form.ends);
            page::set_value(list, chosen);
            page::set_disabled(list, !form.can_set_route);
        }
        page::write_html(ADD, &form.others);
        page::set_disabled(ADD, !form.has_others);
        page::write_html(REMOVE, &form.stops);
        let route = r#"[data-action="set-transit-route"]"#;
        page::set_disabled(route, !form.can_set_route);
        let append = r#"[data-action="append-transit-stop"]"#;
        page::set_disabled(append, !form.can_set_route || !form.has_others);
        page::set_hidden("#transit-route-help", form.can_set_route);
        page::write("#transit-route-help", form.help);
        page::set_value(HEADWAY, &form.headway);
        page::set_value(FARE, &form.fare);
        page::set_value(FLEET, &form.fleet);
        if let Some(box_) = page::find::<HtmlInputElement>(ENABLED) {
            box_.set_checked(form.is_enabled);
        }
        let line = chosen_line();
        let selected = line.and_then(|number| self.city.transit().lines().get(&number));
        let is_metro = selected.is_some_and(|it| it.mode == TransitMode::Metro);
        page::set_value(
            CONNECTION_HOLD,
            &selected
                .map_or(0, |it| it.connection_hold_ticks)
                .to_string(),
        );
        page::set_disabled(CONNECTION_HOLD, !is_metro);
        page::set_disabled(
            r#"[data-action="apply-transit-connection-hold"]"#,
            !is_metro,
        );
        page::set_disabled(r#"[data-action="delete-transit-line"]"#, line.is_none());
        let missing = line.and_then(|it| lines::missing_tunnels(&self.city, it));
        page::set_hidden("[data-transit-tunnels]", missing.is_none());
        page::write("[data-transit-tunnels-help]", &missing.unwrap_or_default());
        self.show_service();
        self.show_coach();
    }

    /// How the line and all others do.
    pub fn show_service(&self) {
        let status = lines::status(&self.city, chosen_line());
        page::write_html("[data-transit-summary]", &status);
        let selected = chosen_line().and_then(|number| self.city.transit().lines().get(&number));
        page::write(
            "[data-transit-connection-hold-status]",
            &lines::connection_hold_status(selected),
        );
        let vehicle = page::value(VEHICLE);
        page::write_html(VEHICLE, &lines::vehicles(&self.city));
        let is_there = VehicleNumber::read(&vehicle)
            .is_some_and(|it| self.city.transit().vehicles().contains_key(&it));
        if is_there {
            page::set_value(VEHICLE, &vehicle);
        }
        let operations = operations_html(self.city.transit());
        page::write_html("[data-transit-operations]", &operations);
    }

    fn after_transit(&mut self, result: Result<(), String>, done: &str) {
        self.after_line(result.map(|()| done.to_owned()));
    }

    /// `result` has what the player reads.
    fn after_line(&mut self, result: Result<String, String>) {
        self.edited();
        self.tell(result);
        self.show_lines(None);
        self.show_legend();
    }

    /// Whether a button was for public transport.
    pub fn transit_click(&mut self, action: &str) -> bool {
        match action {
            "toggle-integrated-fares" => {
                let enabled = !self.city.transit().integrated_fares();
                self.city.set_integrated_fares(enabled);
                self.after_line(Ok(if enabled {
                    "Integrated transfer fares enabled.".to_owned()
                } else {
                    "Integrated transfer fares disabled; outstanding rights ended.".to_owned()
                }));
            }
            "sample-transit-fare" => {
                page::write("[data-transit-fare-result]", &fare_settlement(&self.city));
            }
            "create-transit-line" => self.create_line(),
            "set-transit-route" => {
                let ends = [FROM, TO].map(|it| StopNumber::read(&page::value(it)));
                match (chosen_line(), ends) {
                    (Some(line), [Some(from), Some(to)]) if from != to => {
                        let result = lines::set_stops(&mut self.city, line, &[from, to]);
                        self.after_transit(result, "Route updated.");
                    }
                    _ => self.say(
                        "Choose a line and two different compatible stops.",
                        Mood::Bad,
                    ),
                }
            }
            "append-transit-stop" => match (chosen_line(), StopNumber::read(&page::value(ADD))) {
                (Some(line), Some(stop)) => {
                    let result = lines::append(&mut self.city, line, stop);
                    self.after_transit(result, "Stop appended.");
                }
                _ => self.say("Choose a line and stop.", Mood::Bad),
            },
            "remove-transit-stop" => {
                match (chosen_line(), StopNumber::read(&page::value(REMOVE))) {
                    (Some(line), Some(stop)) => {
                        let result = lines::remove(&mut self.city, line, stop);
                        self.after_transit(result, "Stop removed.");
                    }
                    _ => self.say("Choose a line and route stop.", Mood::Bad),
                }
            }
            "dig-metro-tunnels" => {
                if let Some(line) = chosen_line() {
                    let result = lines::dig_tunnels(&mut self.city, line);
                    self.after_line(result);
                }
            }
            "delete-transit-line" => {
                if let Some(line) = chosen_line() {
                    let result = lines::delete(&mut self.city, line);
                    self.after_line(result);
                }
            }
            "apply-transit-config" => self.apply_service(),
            "apply-transit-connection-hold" => {
                let number = chosen_line();
                let ticks = page::value(CONNECTION_HOLD).parse::<u64>().ok();
                match (number, ticks) {
                    (Some(line), Some(ticks)) => {
                        let result = lines::apply_connection_hold(&mut self.city, line, ticks);
                        self.after_transit(result, "Timed connection setting applied.");
                    }
                    _ => self.say("Choose a metro line and valid hold limit.", Mood::Bad),
                }
            }
            "inspect-transit-line" => {
                if let Some(it) = chosen_line().and_then(|it| inspect::line(&self.city, it)) {
                    self.show_inspection(&it);
                }
            }
            "inspect-transit-vehicle" => {
                let vehicle = VehicleNumber::read(&page::value(VEHICLE));
                if let Some(it) = vehicle.and_then(|it| inspect::vehicle(&self.city, it)) {
                    self.show_inspection(&it);
                }
            }
            _ => return false,
        }
        true
    }

    fn create_line(&mut self) {
        let (kind, name) = (
            page::value("[data-transit-mode]"),
            page::value("[data-transit-name]"),
        );
        let line = self.city.create_line(mode(&kind), &name);
        self.edited();
        self.show_lines(line);
        self.say(&format!("Created {kind} line."), Mood::Good);
    }

    fn apply_service(&mut self) {
        let Some(line) = chosen_line() else {
            self.say("Create or select a transit line first.", Mood::Bad);
            return;
        };
        for (label, field) in [("Headway", HEADWAY), ("Fare", FARE), ("Fleet", FLEET)] {
            let field = page::find::<HtmlInputElement>(field);
            if let Some(field) = field.filter(|it| !it.report_validity()) {
                let reason = field.validation_message().unwrap_or_default();
                self.say(&format!("{label}: {reason}"), Mood::Bad);
                return;
            }
        }
        let settings = Settings {
            headway: page::number(HEADWAY),
            fare: page::number(FARE),
            fleet: page::number(FLEET),
            is_enabled: page::is_ticked(ENABLED),
        };
        let result = lines::apply(&mut self.city, line, settings);
        self.after_transit(result, "Transit service settings applied.");
    }
}
