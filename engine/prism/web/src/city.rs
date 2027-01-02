//! The panel for the city: the weather to come, those on the streets and the player's
//! own ground.

use prism_city::chronicle::NoteRefusal;
use prism_city::city::City;
use prism_city::city::sights::StormTest;
use prism_city::difficulty::Difficulty;
use prism_city::goals::Reward;
use prism_city::grants::{Ask, Project, Stage};
use prism_city::maps::{VALLEY_ROAD, VALLEY_ROAD_END};
use prism_city::opinion::Concern;
use prism_city::referendums::Question;
use prism_city::services::Department;
use prism_domain::mods::ModFile;
use prism_domain::world::raster::{RasterError, TerrainRaster};
use prism_domain::world::types::SurfaceWaterClass;
use prism_game::numbers::plain;
use prism_game::panels::{
    air, appeals, attendance, budget, campaign, carbon, chronicle, climate, community, council,
    counselors, culture, deadlines, difficulty, drought, earthquakes, elections, emission_tax,
    escape, family_doctors, flood_insurance, floods, flu, goals, grants, groundwater, hearings,
    inspections, justice, long_illness, medicines, mods, nightlife, opinion, oversight,
    park_lights, petitions, promises, protests, reconstruction, referendum, reputation, reversals,
    step_free, storms, street_trees, unmatched, weather,
};
use prism_game::scene::camera::Point;
use prism_game::streets::{self, Kind};
use prism_game::tools::{TOOLS, lock};
use prism_game::undo::Undo;
use prism_world::climate::Scenario;
use prism_world::detention::DetentionTest;
use web_sys::{Element, HtmlButtonElement};

use crate::app::App;
use crate::hud::Mood;
use crate::page;

/// How close the camera at least gets to those that the player looks for.
const FINDER_ZOOM: f64 = 1.25;
/// Streets of the living city.
const MARKET_STREET: (usize, usize) = (56, 36);
/// Where the road into the valley ends, with the river and the ridge around it.
const VALLEY: (usize, usize) = (VALLEY_ROAD, VALLEY_ROAD_END + 3);
/// Where players choose how hard a new city is.
const DIFFICULTY: &str = "[data-difficulty]";
/// The same for maps of their own.
const IMPORT_DIFFICULTY: &str = "[data-import-difficulty]";
const WARMING: &str = r#"[data-testid="climate-scenario-result"]"#;
const STORM: &str = r#"[data-testid="storm-surface-result"]"#;
const DETENTION: &str = r#"[data-testid="storm-detention-result"]"#;
const STORM_FORM: &str = "Storm impact comparison";
const DETENTION_FORM: &str = "Stormwater detention comparison";
const JOIN_AGREEMENT: &str = r#"[data-action="join-agreement"]"#;
const LEAVE_AGREEMENT: &str = r#"[data-action="leave-agreement"]"#;
const ACCEPT_GRANT: &str = r#"[data-action="accept-grant"]"#;
/// Those that ask the region for a better offer.
const ASKS: [(Ask, &str); 2] = [
    (Ask::Money, r#"[data-action="ask-money"]"#),
    (Ask::Time, r#"[data-action="ask-time"]"#),
];
const SCANDAL_ANSWERS: &str = "[data-scandal-answers]";
const PETITION_ANSWERS: &str = "[data-petition-answers]";
const PROTEST_ANSWERS: &str = "[data-protest-answers]";
const GIVE_PROMISE: &str = r#"[data-action="give-promise"]"#;
const START_CAMPAIGN: &str = r#"[data-action="start-campaign"]"#;
const CALL_REFERENDUM: &str = r#"[data-action="call-referendum"]"#;
const IMPORT_STATUS: &str = "[data-terrain-import-status]";
const UNDO: &str = r#"[data-do="undo"]"#;
const REDO: &str = r#"[data-do="redo"]"#;
const IMPORT_START: &str = r#"[data-action="start-imported-city"]"#;

fn show_lines(selector: &str, lines: &[String]) {
    let line = |it: &String| format!("<p>{}</p>", escape(it));
    page::write_html(selector, &lines.iter().map(line).collect::<String>());
}

/// Replaces a result, if there is one.
fn replace_result(selector: &str, text: &str) {
    if page::find::<Element>(selector).is_some_and(|it| it.has_child_nodes()) {
        show_lines(selector, &[text.to_owned()]);
    }
}

fn field(form: &Element, name: &str) -> f64 {
    let field = page::find_in::<Element>(form, &format!(r#"[name="{name}"]"#));
    let text = field.as_ref().map(page::value_of).unwrap_or_default();
    // As in the game, an empty field is zero.
    if text.is_empty() {
        0.0
    } else {
        text.parse().unwrap_or(f64::NAN)
    }
}

fn raster_error(error: &RasterError) -> &'static str {
    match error {
        RasterError::TooLarge => "Terrain raster exceeds the 1 MiB size limit.",
        RasterError::Json => "Terrain raster must be valid JSON.",
        RasterError::NotAnObject => "Terrain raster must be a JSON object.",
        RasterError::Format => "Unsupported terrain raster format or field.",
        RasterError::Size => "Terrain raster width and height must each be 8–128 cells.",
        RasterError::Spacing => "Terrain raster cell spacing must be 5–250 meters.",
        RasterError::Seed => "Terrain raster seed must be an unsigned 32-bit integer.",
        RasterError::Elevation => {
            "Supply one finite elevation per cell, between −500 and 9,000 meters."
        }
        RasterError::Water => {
            "Supply one explicit water class per cell: none, lake, river, or coast."
        }
        RasterError::TargetSize => {
            "Terrain raster target width and height must each be 8–128 cells."
        }
        RasterError::AspectRatio => "Terrain raster target must keep the source aspect ratio.",
        RasterError::TargetSpacing => "Terrain raster target cell spacing must be 5–250 meters.",
        RasterError::NoLandAtEdge => {
            "Leave at least one land cell on the map boundary for a regional road."
        }
    }
}

/// Whether a road can lead out of the map.
fn has_way_out(city: &City) -> bool {
    let grid = &city.world.terrain().grid;
    let buildable = &city.world.terrain().buildable;
    let is_edge = |cell: usize| {
        let (x, y) = (cell % grid.width, cell / grid.width);
        x == 0 || y == 0 || x + 1 == grid.width || y + 1 == grid.height
    };
    (0..buildable.len()).any(|cell| is_edge(cell) && buildable[cell] != 0)
}

/// The level that the player chose in a field.
fn chosen(field: &str) -> Difficulty {
    let choice = page::find::<Element>(field).map(|it| page::value_of(&it));
    let choice = choice.and_then(|it| difficulty::of_id(&it));
    choice.unwrap_or_default()
}

fn campaign_topic() -> Option<Concern> {
    let field = page::find::<Element>("[data-campaign-topic]")?;
    campaign::topic_of(&page::value_of(&field))
}

fn referendum_question() -> Option<Question> {
    let field = page::find::<Element>("[data-referendum-question]")?;
    referendum::question_of(&page::value_of(&field))
}

impl App {
    /// What people think, the weather, droughts, storms, floods, earthquakes and the flu.
    pub fn show_mood(&self) {
        page::write("[data-difficulty-status]", &difficulty::status(&self.city));
        let is_sandbox = self.city.difficulty() == Difficulty::Sandbox;
        page::set_hidden("[data-level-row]", is_sandbox);
        page::write_html("[data-reputation]", &reputation::html(&self.city));
        page::write_html("[data-opinion]", &opinion::html(&self.city));
        page::write_html("[data-unmatched]", &unmatched::html(&self.city));
        page::write("[data-term-charter]", elections::charter(&self.city));
        page::set_disabled(
            r#"[data-action="adopt-term-limits"]"#,
            self.city.elections().charter_adopted().is_some(),
        );
        self.show_campaign();
        self.show_referendum();
        self.show_council_bond_vote();
        page::write_html("[data-weather]", &weather::html(&self.city));
        page::write("[data-cooling-status]", &weather::centers(&self.city));
        page::write_html("[data-goals]", &goals::html(&self.city));
        page::write_html("[data-mods]", &mods::html(&self.city));
        self.show_locks();
        self.show_carbon();
        page::set_hidden(
            "[data-grant-application]",
            !matches!(self.city.grants().stage(), Stage::None),
        );
        page::write("[data-grants]", &grants::status(&self.city));
        page::set_hidden(ACCEPT_GRANT, !grants::is_offered(&self.city));
        page::write("[data-bargain]", &grants::bargain(&self.city));
        for (ask, button) in ASKS {
            page::set_hidden(button, !grants::can_ask(&self.city, ask));
        }
        page::write("[data-oversight]", &oversight::status(&self.city));
        page::write("[data-reversals]", &reversals::status(&self.city));
        page::write("[data-scandal]", &oversight::scandal(&self.city));
        page::set_hidden(SCANDAL_ANSWERS, !oversight::can_answer(&self.city));
        page::write("[data-petitions]", &petitions::status(&self.city));
        page::write_html("[data-petition-votes]", &petitions::votes(&self.city));
        page::set_hidden(PETITION_ANSWERS, !petitions::can_answer(&self.city));
        let past = petitions::past(&self.city).unwrap_or_default();
        page::write("[data-past-petitions]", &past);
        page::write("[data-protests]", &protests::status(&self.city));
        page::write_html("[data-protest-votes]", &protests::votes(&self.city));
        page::set_hidden(PROTEST_ANSWERS, self.city.protests().march().is_none());
        page::write_html("[data-drought]", &drought::html(&self.city));
        page::write("[data-saving-status]", drought::saving(&self.city));
        page::write("[data-wells-status]", &groundwater::status(&self.city));
        page::write_html("[data-storms]", &storms::html(&self.city));
        page::write("[data-crew-status]", &storms::crews(&self.city));
        page::write_html("[data-air]", &air::html(&self.city));
        page::write("[data-filters-status]", &air::filters(&self.city));
        page::write("[data-emission-status]", &emission_tax::status(&self.city));
        page::write_html("[data-earthquakes]", &earthquakes::html(&self.city));
        page::write("[data-safer-status]", &earthquakes::preparation(&self.city));
        page::write("[data-code-status]", &earthquakes::code(&self.city));
        page::write(
            "[data-inspections-status]",
            &inspections::status(&self.city),
        );
        page::write_html("[data-floods]", &floods::html(&self.city));
        page::write("[data-barrier-status]", &floods::barriers(&self.city));
        page::write(
            "[data-insurance-status]",
            &flood_insurance::status(&self.city),
        );
        page::write(
            "[data-rebuilding-status]",
            &reconstruction::status(&self.city),
        );
        page::write_html("[data-flu]", &flu::html(&self.city));
        page::write_html("[data-attendance]", &attendance::html(&self.city));
        page::write("[data-meals-status]", &attendance::meals(&self.city));
        page::write("[data-catch-up-status]", &attendance::catch_up(&self.city));
        page::write("[data-buses-status]", &attendance::buses(&self.city));
        page::write_html("[data-justice]", &justice::html(&self.city));
        page::write("[data-court-status]", &justice::court_status(&self.city));
        page::write("[data-sentence-status]", &justice::status(&self.city));
        page::refresh_html("[data-chronicle]", &chronicle::html(&self.city));
        page::write("[data-hearings-status]", &hearings::status(&self.city));
        page::write("[data-deadlines-status]", &deadlines::status(&self.city));
        page::write(
            "[data-park-lights-status]",
            &park_lights::status(&self.city),
        );
        page::write(
            "[data-street-trees-status]",
            &street_trees::status(&self.city),
        );
        page::write("[data-step-free-status]", &step_free::status(&self.city));
        page::write("[data-culture-status]", &culture::status(&self.city));
        page::write("[data-culture-month-status]", &culture::month(&self.city));
        page::write_html("[data-traditions]", &culture::html(&self.city));
        page::write("[data-counselors-status]", &counselors::status(&self.city));
        page::refresh_html(
            "[data-counseling-desk-controls]",
            &counselors::desk_controls(&self.city),
        );
        page::write("[data-doctors-status]", &family_doctors::status(&self.city));
        page::write(
            "[data-referrals-status]",
            &family_doctors::referral_status(&self.city),
        );
        page::write("[data-community-status]", &community::status(&self.city));
        page::refresh_html(
            "[data-community-area-controls]",
            &community::area_controls(&self.city),
        );
        page::write_html("[data-long-illness]", &long_illness::html(&self.city));
        page::write("[data-medicines-status]", &medicines::status(&self.city));
        page::write(
            "[data-opening-hours-status]",
            &nightlife::status(&self.city),
        );
        page::write(
            "[data-checkups-status]",
            &long_illness::checkups(&self.city),
        );
        page::write("[data-distance-status]", &flu::distance(&self.city));
        page::write("[data-guests-status]", &flu::guests(&self.city));
        page::write("[data-laboratory-status]", &flu::laboratory(&self.city));
        page::write("[data-vaccination-status]", &flu::vaccinations(&self.city));
    }

    /// What the campaign and the promise that the player looks at would do.
    pub fn show_campaign(&self) {
        let offer = campaign_topic().map(|topic| campaign::offer(&self.city, topic));
        page::set_disabled(START_CAMPAIGN, !matches!(offer, Some(Ok(_))));
        let text = offer.map(|it| it.unwrap_or_else(|why| why));
        page::write("[data-campaign-offer]", &text.unwrap_or_default());
        let offer = campaign_topic().map(|topic| promises::offer(&self.city, topic));
        page::set_disabled(GIVE_PROMISE, !matches!(offer, Some(Ok(_))));
        let text = offer.map(|it| it.unwrap_or_else(|why| why));
        page::write("[data-promise-offer]", &text.unwrap_or_default());
    }

    /// What the vote that the player looks at would bring.
    pub fn show_referendum(&self) {
        let offer = referendum_question().map(|it| referendum::offer(&self.city, it));
        page::set_disabled(CALL_REFERENDUM, !matches!(offer, Some(Ok(_))));
        let text = offer.map(|it| it.unwrap_or_else(|why| why));
        page::write("[data-referendum-offer]", &text.unwrap_or_default());
        page::write(
            "[data-referendum-answers]",
            &referendum::answers(&self.city),
        );
    }

    fn show_council_bond_vote(&self) {
        let offer = self.city.council_bond_offer();
        page::write(
            "[data-council-bond-vote-status]",
            &council::status(&self.city, offer),
        );
        page::set_disabled(r#"[data-action="vote-on-bonds"]"#, offer.is_err());
    }

    fn vote_on_bonds(&mut self) {
        let result = self.city.vote_on_bonds();
        if result.is_ok() {
            self.edited();
            self.show_mood();
        }
        self.tell(
            result
                .map(|tally| {
                    if tally.passed() {
                        "Council passed the bond motion."
                    } else {
                        "Council rejected the bond motion."
                    }
                    .to_owned()
                })
                .map_err(council::why_not),
        );
    }

    fn call_referendum(&mut self) {
        let Some(question) = referendum_question() else {
            return;
        };
        let result = self.city.call_referendum(question);
        let result = result.map(|price| referendum::called(&self.city, question, price));
        self.tell(result.map_err(|why| referendum::why_not(&self.city, question, why)));
        self.edited();
        self.show_mood();
        self.show_books();
    }

    fn show_carbon(&self) {
        let city = &self.city;
        page::write("[data-carbon]", &carbon::footprint(city));
        page::write("[data-batteries]", &carbon::batteries(city));
        page::write("[data-power-sales-status]", &carbon::power_sales(city));
        page::write("[data-clean-power-status]", &carbon::clean_power(city));
        page::write("[data-climate-agreement]", &carbon::agreement(city));
        let is_in = city.carbon().is_in_agreement();
        page::set_hidden(JOIN_AGREEMENT, is_in);
        page::set_hidden(LEAVE_AGREEMENT, !is_in);
    }

    fn change_agreement(&mut self, joins: bool) {
        let (result, done, next) = if joins {
            let result = self.city.join_climate_agreement();
            (result, "The city joined the agreement.", LEAVE_AGREEMENT)
        } else {
            let result = self.city.leave_climate_agreement();
            (result, "The city left the agreement.", JOIN_AGREEMENT)
        };
        let is_done = result.is_ok();
        self.tell(result.map(|()| done.to_owned()).map_err(carbon::why_not));
        self.edited();
        self.show_mood();
        if is_done {
            page::focus(next);
        }
    }

    fn bargain(&mut self, ask: Ask) {
        let result = self.city.bargain(ask);
        let result = result.map(|grant| grants::changed(&grant));
        self.tell(result.map_err(|it| grants::why_not(it).to_owned()));
        self.edited();
        self.show_mood();
    }

    fn take_reward(&mut self, reward: Reward) {
        let result = self.city.choose_reward(reward);
        self.tell(goals::taken(reward, result));
        self.edited();
        self.show_mood();
        self.show_books();
    }

    fn grow_step_by_step(&mut self, is_wanted: bool) {
        self.city.grow_step_by_step(is_wanted);
        self.edited();
        self.say(goals::chosen(is_wanted), Mood::Good);
        self.show_mood();
    }

    /// Adds the mod that a player chose.
    pub fn add_mod(&mut self, file: Result<ModFile, String>) {
        let result = file.and_then(|file| {
            let result = self.city.add_mod(&file);
            mods::added(&file, result)
        });
        let is_added = result.is_ok();
        self.tell(result);
        if is_added {
            self.edited();
            self.show_mood();
        }
    }

    /// Marks the tools that the player does not have yet.
    fn show_locks(&self) {
        for spec in &TOOLS {
            let tile = page::find::<Element>(&format!(r#"[data-tool="{}"]"#, spec.id));
            if let Some(tile) = tile {
                let is_locked = lock(&self.city, spec.tool).is_some();
                page::set_class(&tile, "locked", is_locked);
                page::set_attribute(&tile, "aria-disabled", &is_locked.to_string());
            }
        }
    }

    fn apply_for_grant(&mut self) {
        let Some(field) = page::find::<Element>("[data-grant-project]") else {
            return;
        };
        let project = match page::value_of(&field).as_str() {
            "work" => Project::Work,
            "services" => Project::Services,
            "health" => Project::Health,
            "parks" => Project::Parks,
            _ => return,
        };
        match self.city.apply_for_grant(project) {
            Ok(_) => {
                self.tell(Ok::<_, &str>(
                    "Application approved. Review the offer before accepting.".to_owned(),
                ));
                self.edited();
                self.show_mood();
            }
            Err(reason) => self.tell(Err::<String, _>(grants::application_refusal(reason))),
        }
    }

    fn accept_grant(&mut self) {
        let result = self.city.accept_grant();
        let result = result.map(|grant| grants::accepted(&grant));
        self.tell(result.map_err(|_| grants::status(&self.city)));
        self.edited();
        self.show_mood();
        self.show_books();
    }

    fn sample_site_hearings(&self) {
        page::write_html("[data-site-hearings]", &hearings::site_options(&self.city));
    }

    fn hold_site_hearing(&mut self) {
        let value = page::value(r#"[data-testid="site-hearing-permit"]"#);
        let Some((key, filed)) = value
            .rsplit_once('|')
            .and_then(|(key, filed)| Some((key, filed.parse::<i64>().ok()?)))
        else {
            self.tell(Err::<String, _>("Choose a pending permit."));
            return;
        };
        let result = self.city.hold_site_hearing(key, filed);
        if result.is_ok() {
            self.edited();
            self.show_panel();
            self.show_books();
        }
        self.tell(
            result
                .map(|delay| format!("Site hearing scheduled: {delay} more ticks."))
                .map_err(hearings::site_refusal),
        );
        self.sample_site_hearings();
        page::focus(r#"[data-testid="sample-site-hearings"]"#);
    }

    fn expand_freight_slots(&mut self) {
        let expected = page::find::<Element>(r#"[data-action="expand-freight-slots"]"#)
            .and_then(|button| button.get_attribute("data-before"))
            .and_then(|value| value.parse::<u64>().ok());
        let Some(expected) = expected else { return };
        let result = self.city.expand_freight_slots(expected);
        if result.is_ok() {
            self.edited();
            self.show_panel();
            self.show_books();
        }
        self.tell(
            result
                .map(|quote| format!("Contract paid: {} concurrent freight slots.", quote.after))
                .map_err(prism_game::panels::economy::freight_expansion_refusal),
        );
    }

    fn continue_firm_appeal(&mut self) {
        let result = self.city.continue_appeal();
        if result.is_ok() {
            self.edited();
            self.show_panel();
            self.show_books();
        }
        self.tell(
            result
                .map(|appeal| format!("Continuance paid. Answer by tick {}.", appeal.until))
                .map_err(appeals::continuance_refusal),
        );
    }

    fn answer_firms(&mut self, is_promise: bool) {
        let result = if is_promise {
            let result = self.city.promise_appeal();
            result.map(|it| appeals::promised(&it))
        } else {
            let result = self.city.decline_appeal();
            result.map(|it| appeals::declined(&it))
        };
        self.tell(result.map_err(|_| appeals::status(&self.city)));
        self.edited();
        self.show_panel();
    }

    fn write_note(&mut self) {
        const NOTE: &str = "[data-note]";
        let result = self.city.write_note(&page::value(NOTE));
        if result.is_ok() {
            page::set_value(NOTE, "");
        }
        self.after_note(result, "Your note is in the chronicle.");
    }

    pub fn remove_note(&mut self, number: &str) {
        let Ok(number) = number.parse() else { return };
        let result = self.city.remove_note(number).map(drop);
        self.after_note(result, "The note is gone.");
    }

    fn after_note(&mut self, result: Result<(), NoteRefusal>, good: &str) {
        let result = result.map(|()| good.to_owned());
        self.tell(result.map_err(chronicle::why_not));
        self.edited();
        self.show_mood();
    }

    fn answer_petition(&mut self, is_promise: bool) {
        let result = if is_promise {
            let result = self.city.promise_petition();
            result.map(|it| petitions::promised(&it))
        } else {
            let result = self.city.decline_petition();
            result.map(|it| petitions::declined(&it))
        };
        self.tell(result.map_err(|_| petitions::status(&self.city)));
        self.edited();
        self.show_mood();
    }

    fn answer_scandal(&mut self, is_honest: bool) {
        let result = if is_honest {
            let result = self.city.admit_fraud();
            result.map(oversight::admitted)
        } else {
            let result = self.city.deny_fraud();
            result.map(|()| oversight::DENIED.to_owned())
        };
        self.tell(result.map_err(|_| oversight::scandal(&self.city)));
        self.edited();
        self.show_mood();
        self.show_books();
    }

    fn answer_protest(&mut self, is_talk: bool) {
        let result = if is_talk {
            let result = self.city.talk_with_protesters();
            result.map(|it| protests::talked(&it))
        } else {
            let result = self.city.clear_protest();
            result.map(|it| protests::cleared(&it))
        };
        self.tell(result.map_err(|it| protests::refusal(it).to_owned()));
        self.edited();
        self.show_mood();
    }

    fn give_promise(&mut self) {
        let Some(topic) = campaign_topic() else {
            return;
        };
        let result = self.city.give_promise(topic);
        let result = result.map(|it| promises::given(&it));
        self.tell(result.map_err(|why| promises::why_not(&self.city, why)));
        self.edited();
        self.show_mood();
    }

    fn start_campaign(&mut self) {
        let Some(topic) = campaign_topic() else {
            return;
        };
        let result = self.city.start_campaign(topic);
        let result = result.map(|price| campaign::begun(topic, price));
        self.tell(result.map_err(|why| campaign::why_not(&self.city, why)));
        self.edited();
        self.show_mood();
        self.show_books();
    }

    pub fn show_street_counts(&self) {
        for kind in Kind::ALL {
            let count = streets::targets(&self.city, self.show.travelers(), kind).len();
            let button =
                page::find::<HtmlButtonElement>(&format!(r#"[data-find="{}"]"#, kind.id()));
            if let Some(button) = button {
                page::write_to(&button, &format!("{} ({count})", kind.label()));
                button.set_disabled(count == 0);
            }
        }
    }

    /// Goes to the next one of a kind on the streets.
    pub fn find_traveler(&mut self, name: &str) {
        let Some(at) = Kind::ALL.iter().position(|it| it.id() == name) else {
            return;
        };
        let targets = streets::targets(&self.city, self.show.travelers(), Kind::ALL[at]);
        let count = targets.len();
        if count == 0 {
            self.show_street_counts();
            let text = "That trip has ended. Choose another active journey.";
            self.say(text, Mood::Good);
            return;
        }
        let next = self.found[at] % count;
        self.found[at] = next + 1;
        let target = &targets[next];
        self.open_panel(None);
        self.pick_tool("inspect");
        self.selected = Some(target.cell);
        let zoom = self.show.camera.zoom();
        if let Some(solid) = self.in_solid() {
            solid.come_near();
        } else if zoom < FINDER_ZOOM {
            let corner = Point::new(0.0, 0.0);
            self.show.camera.zoom_by(FINDER_ZOOM / zoom, corner);
        }
        self.look_at(target.cell, true);
        self.show_inspector();
        if let Some(trip) = target.trip {
            let mode = Kind::ALL[at].id();
            self.follow(&format!("person-trip:{trip}/{mode}"));
        }
        page::focus("#world");
        self.say(
            &format!("{} · {} of {count}", target.label, next + 1),
            Mood::Good,
        );
    }

    /// Inspect a sampled site's live building; never select its replacement.
    pub fn inspect_service_reach(&mut self, button: &Element) {
        let attribute = |name| button.get_attribute(name);
        let cell = ["data-x", "data-y"]
            .map(|name| attribute(name).and_then(|it| it.parse::<usize>().ok()));
        let sampled = attribute("data-reach-building").and_then(|it| it.parse::<u64>().ok());
        let current = if let [Some(x), Some(y)] = cell {
            let grid = &self.city.world.terrain().grid;
            (x < grid.width && y < grid.height)
                .then(|| y * grid.width + x)
                .and_then(|at| self.city.buildings().id_at(at))
                .map(|id| id.packed())
        } else {
            None
        };
        if let [Some(x), Some(y)] = cell
            && sampled.is_some()
            && sampled == current
        {
            let cell = (x, y);
            self.pick_tool("inspect");
            self.selected = Some(cell);
            self.look_at(cell, true);
            self.show_inspector();
        } else {
            self.say(
                "That sampled building no longer exists. Sample again.",
                Mood::Bad,
            );
        }
    }

    /// Whether a button was for the city panel.
    pub fn city_click(&mut self, action: &str) -> bool {
        match action {
            "apply-counseling-desk" => {
                let selector = "[data-testid=counseling-desk]";
                let site = page::find::<Element>(selector).map(|field| page::value_of(&field));
                if let Some(site) = site {
                    let parsed = if site.is_empty() {
                        Ok(None)
                    } else {
                        site.strip_prefix("service:")
                            .and_then(|part| part.parse::<u64>().ok())
                            .filter(|number| format!("service:{number}") == site)
                            .map(Some)
                            .ok_or_else(|| {
                                "Choose an existing staffed clinic or hospital.".to_owned()
                            })
                    };
                    let result = parsed.and_then(|site| self.city.set_counseling_desk(site));
                    let changed = result.is_ok();
                    self.tell(result.map(|()| "Counseling desk policy updated.".to_owned()));
                    if changed {
                        self.edited();
                        self.show_panel();
                    }
                    page::focus(selector);
                }
            }
            "apply-community-area" => {
                let selector = "[data-testid=community-area]";
                if let Some(field) = page::find::<Element>(selector) {
                    let text = page::value_of(&field);
                    let parsed = if text.is_empty() {
                        Ok(None)
                    } else {
                        text.parse::<u32>()
                            .map(Some)
                            .map_err(|_| "Choose an existing painted policy area.".to_owned())
                    };
                    let result = parsed.and_then(|area| self.city.choose_community_area(area));
                    let changed = result.is_ok();
                    self.tell(
                        result.map(|()| "Neighborhood association scope updated.".to_owned()),
                    );
                    if changed {
                        self.edited();
                        self.show_panel();
                    }
                    let current = self
                        .city
                        .community()
                        .area()
                        .map(|area| area.to_string())
                        .unwrap_or_default();
                    page::set_value(selector, &current);
                    page::focus(selector);
                }
            }
            "road-access-audit" => {
                let html = budget::road_access_with_shed(&self.city);
                page::write_html("[data-road-access-audit]", &html);
            }
            "sample-area-opinion" => {
                page::write_html("[data-area-opinion]", &opinion::areas_html(&self.city));
            }
            "sample-service-reach" => {
                let selected = page::find::<Element>("[data-service-reach-department]")
                    .and_then(|field| page::value_of(&field).parse::<u32>().ok())
                    .and_then(Department::from_code);
                if let Some(department) = selected {
                    page::write_html(
                        "[data-service-reach-audit]",
                        &step_free::service_reach(&self.city, department),
                    );
                } else {
                    page::write("[data-service-reach-audit]", "Choose a service to sample.");
                }
            }
            "start-imported-city" => self.start_imported(),
            "adopt-term-limits" => {
                let result = self.city.adopt_term_limits();
                self.tell(
                    result
                        .map(|()| "Two-term charter adopted.".to_owned())
                        .map_err(|_| "The charter is already in force."),
                );
                if result.is_ok() {
                    self.edited();
                    self.show_mood();
                }
            }
            "write-note" => self.write_note(),
            "start-campaign" => self.start_campaign(),
            "give-promise" => self.give_promise(),
            "call-referendum" => self.call_referendum(),
            "vote-on-bonds" => self.vote_on_bonds(),
            "apply-for-grant" => self.apply_for_grant(),
            "accept-grant" => self.accept_grant(),
            "reward-money" => self.take_reward(Reward::Money),
            "reward-tools" => self.take_reward(Reward::Tools),
            "grow-in-steps" => self.grow_step_by_step(true),
            "grow-freely" => self.grow_step_by_step(false),
            "ask-money" => self.bargain(Ask::Money),
            "ask-time" => self.bargain(Ask::Time),
            "join-agreement" => self.change_agreement(true),
            "leave-agreement" => self.change_agreement(false),
            "admit-fraud" => self.answer_scandal(true),
            "deny-fraud" => self.answer_scandal(false),
            "promise-petition" => self.answer_petition(true),
            "decline-petition" => self.answer_petition(false),
            "promise-appeal" => self.answer_firms(true),
            "decline-appeal" => self.answer_firms(false),
            "continue-appeal" => self.continue_firm_appeal(),
            "sample-site-hearings" => self.sample_site_hearings(),
            "apply-site-hearing" => self.hold_site_hearing(),
            "expand-freight-slots" => self.expand_freight_slots(),
            "talk-with-protesters" => self.answer_protest(true),
            "clear-protest" => self.answer_protest(false),
            _ => return false,
        }
        true
    }

    pub fn use_selection(&self, comparison: &str) {
        let (label, result, text) = match comparison {
            "surface" => (
                STORM_FORM,
                STORM,
                "Tile selected. Run the comparison to see its storm impact.",
            ),
            "detention" => (
                DETENTION_FORM,
                DETENTION,
                "Tile selected. Run the comparison to test proposed storage.",
            ),
            _ => return,
        };
        let Some((x, y)) = self.selected else {
            let text = "Inspect a map tile first, or enter its coordinates.";
            show_lines(result, &[text.to_owned()]);
            return;
        };
        let form = format!(r#"[aria-label="{label}"]"#);
        page::set_value(&format!(r#"{form} [name="x"]"#), &x.to_string());
        page::set_value(&format!(r#"{form} [name="y"]"#), &y.to_string());
        show_lines(result, &[text.to_owned()]);
    }

    /// Whether a form was about the weather.
    pub fn weather_submit(&mut self, form: &Element) -> bool {
        let number = |name| field(form, name);
        let (x, y) = (number("x"), number("y"));
        match form.get_attribute("aria-label").as_deref() {
            Some("Climate scenario comparison") => {
                let path = page::find_in::<Element>(form, r#"[name="scenario"]"#);
                let path = path.as_ref().map(page::value_of).unwrap_or_default();
                let scenario = match path.as_str() {
                    "baseline" => Scenario::Baseline,
                    "high" => Scenario::High,
                    _ => Scenario::Moderate,
                };
                let lines = climate::warming(&self.city, x, y, number("horizon"), scenario);
                let outside = "That tile is outside the map. Enter coordinates from the Inspector.";
                show_lines(WARMING, &lines.unwrap_or_else(|| vec![outside.to_owned()]));
            }
            Some(STORM_FORM) => {
                let test = StormTest {
                    rainfall_mm: number("rain"),
                    hours: number("hours"),
                    sealed_percent: number("cover"),
                };
                show_lines(STORM, &climate::storm(&self.city, x, y, test));
            }
            Some(DETENTION_FORM) => {
                let test = DetentionTest {
                    rainfall_mm: number("rain"),
                    hours: number("hours"),
                    capacity_m3: number("capacity"),
                };
                show_lines(DETENTION, &climate::detention(&self.city, x, y, test));
            }
            _ => return false,
        }
        true
    }

    /// When the player types into a form about the weather.
    pub fn weather_typed(&self, form: &Element) {
        const TEXT: &str = "Run the comparison again to use the new inputs.";
        match form.get_attribute("aria-label").as_deref() {
            Some("Climate scenario comparison") => replace_result(WARMING, TEXT),
            Some(STORM_FORM) => replace_result(STORM, TEXT),
            Some(DETENTION_FORM) => replace_result(DETENTION, TEXT),
            _ => {}
        }
    }

    /// Results of another city would mislead.
    pub fn forget_weather(&self) {
        self.invalidate_weather("Run a new comparison after loading a city.");
    }

    fn invalidate_weather(&self, notice: &str) {
        replace_result(WARMING, notice);
        replace_result(STORM, notice);
        replace_result(DETENTION, notice);
    }

    pub fn set_raster(&mut self, raster: Option<TerrainRaster>, message: &str) {
        self.raster = raster;
        page::write(IMPORT_STATUS, message);
        page::set_disabled(IMPORT_START, self.raster.is_none());
    }

    pub fn read_raster(&mut self, bytes: &[u8]) {
        match TerrainRaster::parse(bytes) {
            Err(error) => self.set_raster(None, raster_error(&error)),
            Ok(raster) => {
                let wet = raster
                    .water
                    .iter()
                    .filter(|&&it| it != SurfaceWaterClass::None)
                    .count();
                let text = format!(
                    "{} × {} cells at {} m per cell · {wet} water cells. Ready to start a new city.",
                    raster.width,
                    raster.height,
                    plain(raster.meters_per_cell)
                );
                self.set_raster(Some(raster), &text);
            }
        }
    }

    fn start_imported(&mut self) {
        let Some(raster) = self.raster.take() else {
            return;
        };
        match City::found_on_import(&raster) {
            Err(_) => self.set_raster(None, "Could not start the imported city."),
            Ok(city) if !has_way_out(&city) => self.set_raster(
                None,
                "Terrain needs at least one buildable edge cell to add a regional road.",
            ),
            Ok(mut city) => {
                city.begin(chosen(IMPORT_DIFFICULTY));
                self.storage.forget_loads();
                self.open_city(city);
                self.set_speed(0.0);
                self.set_raster(
                    None,
                    "Imported city started. Your previous save was not replaced.",
                );
                self.say(
                    "Imported city started, paused. Connect a road at a buildable edge.",
                    Mood::Good,
                );
            }
        }
    }

    /// Says what the chosen level means.
    pub fn show_difficulty(&self) {
        let hint = difficulty::hint(chosen(DIFFICULTY));
        page::write("[data-difficulty-hint]", hint);
    }

    /// Makes the starter city behind the menu as hard as chosen. Players can only choose
    /// before anything has happened in it.
    pub fn begin_starter(&mut self) {
        if let Ok(mut city) = City::starter() {
            city.begin(chosen(DIFFICULTY));
            self.open_city(city);
            // It is still a preview, which must not replace a city that was saved.
            self.has_started_city = false;
        }
    }

    /// Opens a new starter city instead of the one that is open. Returns whether that worked.
    pub fn start_starter(&mut self) -> bool {
        let Ok(mut city) = City::starter() else {
            return false;
        };
        city.begin(chosen(DIFFICULTY));
        self.open_city(city);
        self.say("A new city. Build from the starter roads.", Mood::Good);
        true
    }

    /// Opens a town that is already full of life. Returns whether that worked.
    pub fn start_living(&mut self) -> bool {
        let Ok(mut city) = City::living() else {
            return false;
        };
        city.begin(chosen(DIFFICULTY));
        self.storage.forget_loads();
        self.open_city(city);
        self.look_at(MARKET_STREET, false);
        self.say(
            "Market Street is running. Open City to find cars, walkers and buses.",
            Mood::Good,
        );
        true
    }

    /// Opens the optional historical fiction start, paused for the first service decision.
    pub fn start_market_charter(&mut self) -> bool {
        let Ok(mut city) = City::market_street_1954() else {
            return false;
        };
        city.begin(chosen(DIFFICULTY));
        self.open_city(city);
        self.set_speed(0.0);
        self.look_at(MARKET_STREET, false);
        self.say("Market Street, 1954. Four shift workers are waiting. Open Transit to restart the bus; track the charter under City → Goals.", Mood::Good);
        true
    }

    /// Opens an empty city in Mountain Valley. Returns whether that worked.
    pub fn start_valley(&mut self) -> bool {
        let Ok(mut city) = City::mountain_valley() else {
            return false;
        };
        city.begin(chosen(DIFFICULTY));
        self.storage.forget_loads();
        self.open_city(city);
        self.set_speed(0.0);
        self.look_at(VALLEY, false);
        self.say(
            "Welcome to Mountain Valley, paused. Build from the road over the river.",
            Mood::Good,
        );
        true
    }

    /// Continues with another city.
    pub fn open_city(&mut self, city: City) {
        if self.history_dialog.open() {
            self.history_dialog.close();
        }
        self.has_started_city = true;
        self.storage.forget_loads();
        self.reset_slots();
        self.replace_city(city);
        self.forget_weather();
        self.undo = Undo::default();
        self.show_undo();
        self.has_done("city-changed");
        self.next_connection = 0;
        self.restart_autosave();
        self.selected = None;
        self.ruler_origin = None;
        self.imports += 1;
        page::set_value("#local-terrain-raster", "");
        self.set_raster(None, "");
        self.look_at_middle(false);

        page::write("[data-transit-fare-result]", "No snapshot sampled yet.");
        page::write_html("[data-road-access-audit]", "");
        page::write("[data-business-network-result]", "No snapshot sampled yet.");
        if self.baseline.is_some() {
            self.forget_housing(
                "Baseline cleared after loading a city. Pin a new baseline to compare changes.",
            );
        }
        self.show_replaced();
    }

    /// Takes back the last edit with a tool on the map.
    pub fn undo_edit(&mut self) {
        let result = self.undo.take_back(&self.city);
        self.go_back_to(result);
    }

    /// Does the last edit again that was taken back.
    pub fn redo_edit(&mut self) {
        let result = self.undo.do_again(&self.city);
        self.go_back_to(result);
    }

    pub(crate) fn go_back_to(&mut self, result: Result<(City, String), &'static str>) {
        let result = result.map(|(city, told)| {
            self.replace_city(city);
            // A restored road or terrain can change the catchment and storage.
            self.invalidate_weather("Run a new comparison after restoring a checkpoint.");
            page::write(
                "[data-transit-fare-result]",
                "Run a new fare settlement check after restoring a checkpoint.",
            );
            page::write("[data-business-network-result]", "No snapshot sampled yet.");
            let tick = self.city.tick;
            if self.baseline.as_ref().is_some_and(|it| it.tick > tick) {
                self.forget_housing("Baseline cleared, as the city went back to before it.");
            }
            self.show_replaced();
            told
        });
        self.show_undo();
        self.tell(result);
    }

    /// Writes on the buttons what they take back or do again.
    pub fn show_undo(&self) {
        let tick = self.city.tick;
        let offers = [
            (UNDO, self.undo.offer(tick), "Nothing to undo", "Ctrl+Z"),
            (
                REDO,
                self.undo.offer_redo(tick),
                "Nothing to redo",
                "Ctrl+Y",
            ),
        ];
        for (selector, offer, nothing, keys) in offers {
            page::set_disabled(selector, offer.is_none());
            let text = offer.unwrap_or_else(|| nothing.to_owned());
            if let Some(button) = page::find::<Element>(selector) {
                let text = format!("{text} ({keys})");
                page::set_attribute(&button, "aria-label", &text);
                page::set_attribute(&button, "data-tooltip", &text);
            }
        }
    }

    /// Puts another city in the place of this one, and forgets what was about this one.
    fn replace_city(&mut self, city: City) {
        page::write("[data-area-opinion]", "No opinion area sampled yet.");
        page::write("[data-site-hearings]", "No permits sampled yet.");
        page::write("[data-service-reach-audit]", "No snapshot sampled yet.");
        self.cancel_gesture();
        self.show.close();
        self.city.replace(city);
        page::write_html("#commissioning-report", "");
        self.edited();
        self.found = Default::default();
        self.round = None;
        if self.is_broken {
            self.city.set_speed(0.0);
        }
        self.is_broken = false;
        self.forget_messages();
        self.pace.restart();
        self.parcel = None;
    }

    fn show_replaced(&mut self) {
        self.show_rates();
        self.taxes_opened();
        self.show_lines(None);
        if self.panel.as_deref() == Some("budget") {
            self.show_books();
        }
        if self.panel.as_deref() == Some("search") {
            self.search();
        }
        self.show_policy();
        self.show_inspector();
        self.show_legend();
    }
}
