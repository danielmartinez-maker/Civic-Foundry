//! The panel for the city's money, and what parking costs.

use std::str::FromStr;

use prism_city::community::SUPPORTS;
use prism_city::evictions::Rule;
use prism_city::flood_insurance::Cover;
use prism_city::inspections::Visits;
use prism_city::profit_tax::ProfitRate;
use prism_city::reconstruction::First;
use prism_city::rent_assistance::Help;
use prism_city::rent_limit::Rise;
use prism_city::services::Department;
use prism_city::subsidies::Support;
use prism_domain::compat::city_save::ByZone;
use prism_domain::emission_tax::EmissionRate;
use prism_domain::flu::Distance;
use prism_domain::js_math::round;
use prism_game::numbers::{grouped, plain};
use prism_game::panels::{
    advertising, apprentices, bonds, budget, community, counselors, credit_history, crowds,
    culture, deadlines, elections, emission_tax, family_allowance, family_doctors, flu,
    groundwater, hearings, inspections, justice, medicines, minimum_wage, neighbors, nightlife,
    park_lights, pensions, profit_tax, recruiting, rescue, reserve_fund, road_appropriation,
    room_tax, seasons, sewage, specialties, step_free, street_trees, subsidies, tariffs,
    utility_board, water,
};
use web_sys::{Element, HtmlDetailsElement, HtmlInputElement};

use crate::app::App;
use crate::hud::Mood;
use crate::page;

/// The choice that makes everyone save water.
const SAVING: &str = "saving";
/// The choice that opens cooling centers.
const OPEN: &str = "open";
/// The choice that has crews stand by.
const ON_CALL: &str = "on-call";
/// The choice that promises pensions.
const PROMISED: &str = "promised";
/// The choice that vaccinates people.
const OFFERED: &str = "offered";
/// The choice that lets everyone read the books of the city.
const PUBLIC: &str = "public";
/// The choice that pays auditors.
const PAID: &str = "paid";
const INSURANCE: &str = "[data-flood-insurance]";
const REBUILDING: &str = "[data-rebuilding]";
const FILTERS: &str = "[data-factory-filters]";
const SAFER: &str = "[data-safer-buildings]";
const INSPECTIONS: &str = "[data-inspections]";
const STRICTNESS: &str = "[data-strictness]";
const REBUILT: &str = "[data-rebuilt]";
const STRONGER: &str = "stronger";
/// The choice that spares new firms the tax on profits.
const SPARED: &str = "spared";
const ZONES: [&str; 3] = ["residential", "commercial", "industrial"];
const COMPARISON: &str = "[data-tax-scenario]";
const STATUS: &str = "[data-tax-scenario-status]";
const BOARD: &str = "board";
const SUMMARY: &str = "[data-tax-scenario-summary]";
const ISSUE: &str = r#"[data-action="issue-bond"]"#;
const ROAD_APPROPRIATION: &str = "[data-road-appropriation]";
const ROAD_APPROPRIATION_FEEDBACK: &str = "[data-road-appropriation-feedback]";
const APPLY: &str = r#"[data-action="apply-tax-scenario"]"#;

fn department(name: &str) -> Option<Department> {
    match name {
        "fire" => Some(Department::Fire),
        "police" => Some(Department::Police),
        "healthcare" => Some(Department::Healthcare),
        "education" => Some(Department::Education),
        "garbage" => Some(Department::Garbage),
        _ => None,
    }
}

fn rates_by_name(rates: &ByZone) -> [(&'static str, f64); 3] {
    let [homes, shops, industry] = ZONES;
    [
        (homes, rates.residential),
        (shops, rates.commercial),
        (industry, rates.industrial),
    ]
}

/// The amount and the months that the player picked for a new bond.
fn bond_wish() -> (f64, u32) {
    fn picked<T: FromStr + Default>(name: &str) -> T {
        let field = page::find::<Element>(&format!("[data-bond-{name}]"));
        let value = field.and_then(|it| page::value_of(&it).parse().ok());
        value.unwrap_or_default()
    }
    (picked("amount"), picked("months"))
}

fn is_comparing() -> bool {
    page::find::<HtmlDetailsElement>(COMPARISON).is_some_and(|it| it.open())
}

/// The rates that the player typed. Missing ones are not numbers.
fn draft() -> ByZone {
    let rate = |zone: &str| page::number(&format!(r#"[data-draft-tax="{zone}"]"#)) / 100.0;
    let [residential, commercial, industrial] = ZONES.map(rate);
    ByZone {
        residential,
        commercial,
        industrial,
    }
}

/// `String(rate * 100)`, but without the noise of some fractions.
fn percent(rate: f64) -> String {
    plain(round(rate * 1e8) / 1e6)
}

impl App {
    /// Sets the fields to what the city has.
    pub fn show_rates(&self) {
        page::set_value("[data-parking-rate]", &plain(self.city.meter_rate()));
        page::set_value("[data-toll-rate]", &plain(self.city.tolls().rate()));
        let is_open = self.city.cooling_centers().is_open();
        page::set_value(
            "[data-cooling-centers]",
            if is_open { OPEN } else { "closed" },
        );
        page::set_value(
            "[data-water-saving]",
            if self.city.is_saving_water() {
                SAVING
            } else {
                "none"
            },
        );
        let is_on_call = self.city.storm_crews().is_on_call();
        page::set_value(
            "[data-storm-crews]",
            if is_on_call { ON_CALL } else { "none" },
        );
        let is_on_call = self.city.flood_barriers().is_on_call();
        page::set_value(
            "[data-flood-barriers]",
            if is_on_call { ON_CALL } else { "none" },
        );
        page::set_value(
            INSURANCE,
            match self.city.flood_insurance().chosen() {
                Cover::None => "none",
                Cover::Half => "half",
                Cover::Full => "full",
            },
        );
        let rate = self.city.emission_tax().rate();
        page::set_value("[data-emission-tax]", emission_tax::choice(rate));
        page::set_value(
            FILTERS,
            if self.city.has_factory_filters() {
                "filters"
            } else {
                "none"
            },
        );
        page::set_value(
            SAFER,
            if self.city.reconstruction().prepares() {
                "safer"
            } else {
                "none"
            },
        );
        let [visits, strictness] = inspections::choices(&self.city);
        page::set_value(INSPECTIONS, visits);
        page::set_value(STRICTNESS, strictness);
        page::set_value(
            REBUILDING,
            match self.city.reconstruction().first() {
                None => "none",
                Some(First::Homes) => "homes",
                Some(First::Firms) => "firms",
            },
        );
        let is_stronger = self.city.reconstruction().is_stronger();
        page::set_value(REBUILT, if is_stronger { STRONGER } else { "same" });
        page::set_value("[data-minimum-wage]", minimum_wage::choice(&self.city));
        page::set_value("[data-families]", family_allowance::choice(&self.city));
        page::set_value(
            "[data-rent-limit]",
            match self.city.rent_limit().rise() {
                None => "none",
                Some(Rise::FivePercent) => "five",
                Some(Rise::TwoPercent) => "two",
                Some(Rise::None) => "frozen",
            },
        );
        page::set_value(
            "[data-evictions]",
            match self.city.evictions().rule() {
                None => "none",
                Some(Rule::SixMonths) => "six",
                Some(Rule::ThreeMonths) => "three",
            },
        );
        page::set_value(
            "[data-rent-assistance]",
            match self.city.rent_assistance().help() {
                Help::None => "none",
                Help::Half => "half",
                Help::Full => "full",
            },
        );
        page::set_value("[data-flu-distance]", flu::rule(self.city.flu().distance()));
        let has_laboratory = self.city.flu().has_laboratory();
        page::set_value(
            "[data-laboratory]",
            if has_laboratory { "run" } else { "none" },
        );
        let is_offered = self.city.flu().is_vaccinating();
        page::set_value(
            "[data-vaccinations]",
            if is_offered { OFFERED } else { "none" },
        );
        let has_meals = self.city.school_attendance().has_meals();
        page::set_value("[data-meals]", if has_meals { OFFERED } else { "none" });
        page::set_value(
            "[data-catch-up]",
            if self.city.school_attendance().has_catch_up() {
                OFFERED
            } else {
                "none"
            },
        );
        let has_buses = self.city.school_attendance().has_buses();
        page::set_value(
            "[data-school-buses]",
            if has_buses { OFFERED } else { "none" },
        );
        page::set_value("[data-court-bench]", justice::bench_choice(&self.city));
        page::set_value("[data-sentence]", justice::choice(&self.city));
        let is_offered = self.city.long_illness().has_checkups();
        page::set_value("[data-checkups]", if is_offered { OFFERED } else { "none" });
        let are_lit = self.city.has_park_lights();
        page::set_value("[data-park-lights]", if are_lit { "lit" } else { "none" });
        let are_set = self.city.deadlines().are_set();
        page::set_value("[data-deadlines]", if are_set { "half" } else { "none" });
        let has_wells = self.city.groundwater().has_wells();
        page::set_value("[data-wells]", if has_wells { "deep" } else { "none" });
        let is_strict = self.city.reconstruction().strict_since().is_some();
        let code = if is_strict { "strict" } else { "none" };
        page::set_value("[data-building-code]", code);
        let support = self.city.community().support();
        page::set_value("[data-community]", community::name(support));
        let are_paid = self.city.family_doctors().are_paid();
        page::set_value(
            "[data-family-doctors]",
            if are_paid { "paid" } else { "none" },
        );
        page::set_value(
            "[data-specialist-referrals]",
            if self.city.family_doctors().specialist_referrals() {
                "offered"
            } else {
                "none"
            },
        );
        let is_built = self.city.step_free().is_built();
        page::set_value("[data-step-free]", if is_built { "built" } else { "none" });
        let are_planted = self.city.street_trees().are_planted();
        page::set_value(
            "[data-street-trees]",
            if are_planted { "planted" } else { "none" },
        );
        page::set_value("[data-reserve-fund]", &reserve_fund::choice(&self.city));
        page::set_value(ROAD_APPROPRIATION, &road_appropriation::choice(&self.city));
        page::write(ROAD_APPROPRIATION_FEEDBACK, "");
        let are_paid = self.city.long_illness().has_medicines();
        page::set_value("[data-medicines]", if are_paid { "paid" } else { "none" });
        let hours = nightlife::name(self.city.opening_hours());
        page::set_value("[data-opening-hours]", hours);
        let are_held = self.city.hearings().are_held();
        page::set_value("[data-hearings]", if are_held { "held" } else { "none" });
        let reach = self.city.advertising().reach();
        page::set_value("[data-advertising]", advertising::name(reach));
        let limit = self.city.hotels().room_limit();
        page::set_value("[data-room-limit]", &limit.to_string());
        page::set_value(
            "[data-hotel-pricing]",
            if self.city.hotels().seasonal_pricing() {
                "seasonal"
            } else {
                "fixed"
            },
        );
        let is_held = self.city.has_winter_market();
        page::set_value(
            "[data-winter-market]",
            if is_held { "held" } else { "none" },
        );
        let funding = self.city.culture().funding();
        page::set_value("[data-culture]", culture::name(funding));
        let are_paid = self.city.counselors().is_paid();
        page::set_value("[data-counselors]", if are_paid { OFFERED } else { "none" });
        let is_public = self.city.press().is_public();
        let has_auditors = self.city.oversight().has_auditors();
        page::set_value("[data-auditors]", if has_auditors { PAID } else { "none" });
        page::set_value("[data-books]", if is_public { PUBLIC } else { "kept" });
        let price = self.city.water_charges().price();
        page::set_value("[data-water-price]", &plain(price));
        let share = self.city.water_charges().firm_share().value();
        page::set_value("[data-water-share]", &plain(share));
        let tax = self.city.hotels().room_tax();
        page::set_value("[data-room-tax]", &tax.to_string());
        let price = self.city.sewage_charges().price();
        page::set_value("[data-sewage-price]", &plain(price));
        let share = self.city.sewage_charges().firm_share().value();
        page::set_value("[data-sewage-share]", &plain(share));
        page::set_value(
            "[data-water-reuse]",
            if self.city.reuses_water() {
                "reclaim"
            } else {
                "discharge"
            },
        );
        let are_paid = self.city.has_apprentices();
        page::set_value("[data-apprentices]", if are_paid { "paid" } else { "none" });
        let recruits = self.city.is_recruiting();
        page::set_value("[data-recruiting]", if recruits { "help" } else { "none" });
        let promoted = specialties::choice(self.city.specialties().promoted());
        page::set_value("[data-promoted]", &promoted);
        let pensions = self.city.pensions();
        let promise = if pensions.is_promised() {
            PROMISED
        } else {
            "none"
        };
        page::set_value("[data-pensions]", promise);
        page::set_value(
            "[data-pension-fund]",
            pensions::choice(pensions.set_aside()),
        );
        let support = self.city.subsidies().support();
        page::set_value("[data-subsidy-share]", &plain(support.share()));
        page::set_value("[data-subsidy-trade]", subsidies::choice(support.trade()));
        let rate = self.city.profit_tax().rate();
        page::set_value("[data-profit-tax]", &plain(rate.share()));
        let relief = if rate.spares_new() { SPARED } else { "none" };
        page::set_value("[data-profit-relief]", relief);
        for (zone, rate) in rates_by_name(self.city.taxes().rates()) {
            page::set_value(&format!(r#"[data-tax="{zone}"]"#), &percent(rate));
        }
        for input in page::all::<HtmlInputElement>("[data-service-budget]") {
            let name = input.get_attribute("data-service-budget");
            if let Some(department) = name.and_then(|it| department(&it)) {
                input.set_value(&plain(self.city.services().funding(department)));
            }
        }
        self.show_speed();
    }

    /// Reads the books of the city anew.
    pub fn show_books(&self) {
        self.show_reserve();
        page::write_html("[data-cash-audit-result]", &budget::cash_audit(&self.city));
        let statement = budget::cash_statement(&self.city);
        page::write_html("[data-municipal-cash-statement]", &statement);
    }

    pub fn show_reserve(&self) {
        page::write("[data-depot-reserve]", &budget::depot_reserve(&self.city));
    }

    /// What water brings in, what the city owes, and what it would pay for the bond that
    /// the player looks at.
    pub fn show_bonds(&mut self) {
        if self.panel.as_deref() != Some("budget") {
            return;
        }
        let city = &self.city;
        page::write("[data-water-status]", &water::status(city));
        page::write("[data-water-tariffs]", &tariffs::of_water(city));
        page::write("[data-sewage-status]", &sewage::status(city));
        page::write("[data-reuse-reading]", &sewage::reuse_reading(city));
        page::write("[data-sewage-tariffs]", &tariffs::of_sewage(city));
        page::write("[data-room-tax-status]", &room_tax::status(city));
        page::write_html("[data-seasons]", &seasons::html(city));
        page::write("[data-winter-market-status]", &seasons::market(city));
        page::write("[data-crowds]", &crowds::status(city));
        page::write("[data-advertising-status]", &advertising::status(city));
        page::write("[data-pension-status]", &pensions::status(city));
        page::write("[data-subsidy-status]", &subsidies::status(city));
        page::write("[data-profit-status]", &profit_tax::status(city));
        page::write("[data-reserve-fund-status]", &reserve_fund::status(city));
        self.show_road_appropriation();
        page::write("[data-utility-board-status]", &utility_board::status(city));
        self.show_board();
        page::write("[data-neighbors]", &neighbors::status(city));
        page::write("[data-bond-status]", &bonds::status(city));
        page::write("[data-credit-history]", &credit_history::status(city));
        let (amount, months) = bond_wish();
        let offer = bonds::offer(city, amount, months);
        page::set_disabled(ISSUE, offer.is_err());
        page::write("[data-bond-offer]", &offer.unwrap_or_else(|why| why));
        let list = bonds::list(city);
        // Only if it is new, so that buttons keep the focus.
        if self.bond_list != list {
            page::write_html("[data-bond-list]", &list);
            self.bond_list = list;
        }
        let rescue = rescue::html(city);
        if self.rescue != rescue {
            page::write_html("[data-rescue]", &rescue);
            self.rescue = rescue;
        }
    }

    pub fn bond_click(&mut self, button: &Element, action: &str) -> bool {
        match action {
            "issue-bond" => {
                let (amount, months) = bond_wish();
                let result = self.city.issue_bond(amount, months);
                let result = result.map(|_| format!("Borrowed ${}.", grouped(amount, 0, 0)));
                let result = result.map_err(|why| bonds::why_not(&self.city, why));
                self.tell(result);
            }
            "repay-bond" => {
                let number = button.get_attribute("data-bond");
                let Some(number) = number.and_then(|it| it.parse().ok()) else {
                    return true;
                };
                let result = self.city.repay_bond(number);
                let result = result.map(|_| format!("Bond {number} is paid back."));
                self.tell(result.map_err(bonds::why_not_repaid));
                page::focus("[data-bond-amount]");
            }
            "refinance-bond" => {
                let number = button.get_attribute("data-bond");
                let Some(number) = number.and_then(|it| it.parse().ok()) else {
                    return true;
                };
                let result = self.city.refinance(number);
                let result = result.map(|it| bonds::refinanced(number, &it));
                self.tell(result.map_err(|why| bonds::why_not_refinanced(&self.city, why)));
                page::focus("[data-bond-amount]");
            }
            "accept-rescue" => {
                let result = self.city.accept_rescue();
                let result = result.map(|it| format!("The region lends ${}.", grouped(it, 0, 0)));
                self.tell(result.map_err(|why| rescue::why_not(&self.city, why)));
                // The region raises low rates.
                self.reset_taxes("");
            }
            "repay-rescue" => {
                let result = self.city.repay_rescue();
                let result = result.map(|_| "The region got its money back.".to_owned());
                self.tell(result.map_err(|why| rescue::why_not(&self.city, why)));
            }
            "default-on-bonds" => {
                let result = self.city.default_on_bonds();
                let result = result.map(|it| format!("Lenders lose ${}.", grouped(it, 0, 0)));
                self.tell(result.map_err(|why| rescue::why_not(&self.city, why)));
            }
            _ => return false,
        }
        self.edited();
        self.show_bonds();
        self.show_books();
        true
    }

    /// Starts the comparison of taxes over with the rates of now.
    pub fn reset_taxes(&mut self, message: &str) {
        let rates = self.city.taxes().rates();
        for (zone, rate) in rates_by_name(rates) {
            page::set_value(&format!(r#"[data-draft-tax="{zone}"]"#), &percent(rate));
        }
        self.compare_taxes(None, message);
    }

    fn compare_taxes(&mut self, draft: Option<ByZone>, message: &str) {
        let is_draft = draft.is_some();
        let html = budget::taxes(&self.city, draft);
        page::set_disabled(APPLY, html.is_none() || !is_draft);
        let status = match &html {
            None => "Enter all three rates between 0% and 25%.",
            Some(_) if !message.is_empty() => message,
            Some(_) if is_draft => "Compared. Apply all rates to make them active.",
            Some(_) => "",
        };
        page::write(STATUS, status);
        page::write_html(SUMMARY, &html.unwrap_or_default());
        self.show_coach();
    }

    /// When the player types into the comparison.
    pub fn taxes_typed(&mut self) {
        page::set_disabled(APPLY, true);
        page::write(STATUS, "Draft changed. Compare before applying.");
        page::write_html(SUMMARY, "");
        self.show_coach();
    }

    pub fn taxes_submitted(&mut self) {
        self.compare_taxes(Some(draft()), "");
    }

    pub fn taxes_opened(&mut self) {
        if is_comparing() {
            self.reset_taxes("");
        }
    }

    pub fn budget_click(&mut self, action: &str) -> bool {
        match action {
            "refresh-depot-reserve" => self.show_reserve(),
            "refresh-cash-audit" => self.show_books(),
            "apply-road-appropriation" => self.apply_road_appropriation(),
            "reset-tax-scenario" => self.reset_taxes(""),
            "apply-tax-scenario" => {
                let result = self.city.set_taxes(draft());
                if let Err(why) = result {
                    page::write(STATUS, &elections::why_not_taxed(&self.city, why));
                } else {
                    self.edited();
                    self.show_rates();
                    self.reset_taxes(
                        "Rates applied. Tax collections reflect these rates at the next settlement.",
                    );
                    page::focus(r#"[data-tax-scenario-form] [type="submit"]"#);
                }
            }
            _ => return false,
        }
        true
    }

    /// Whether a field was one of the budget.
    pub fn budget_change(&mut self, field: &Element) -> bool {
        if let Some(zone) = field.get_attribute("data-tax") {
            self.set_tax(&zone, field);
        } else if let Some(name) = field.get_attribute("data-service-budget") {
            self.fund(&name, field);
        } else if field.has_attribute("data-receiving-window") {
            use prism_domain::economy::ReceivingWindow;
            let window = match page::value_of(field).as_str() {
                "anytime" => ReceivingWindow::Anytime,
                "early" => ReceivingWindow::Early,
                "late" => ReceivingWindow::Late,
                _ => return false,
            };
            self.city.set_receiving_window(window);
            self.edited();
            self.show_panel();
            self.say("Freight receiving hours updated.", Mood::Good);
        } else if field.has_attribute("data-warehouse-admission") {
            use prism_domain::economy::WarehouseAdmission;
            let admission = match page::value_of(field).as_str() {
                "unrestricted" => WarehouseAdmission::Unrestricted,
                "shelfSpace" => WarehouseAdmission::ShelfSpace,
                _ => return false,
            };
            self.city.set_warehouse_admission(admission);
            self.edited();
            self.show_panel();
            self.say("Warehouse receiving capacity updated.", Mood::Good);
        } else if field.has_attribute("data-parking-rate") {
            self.set_parking(field);
        } else if field.has_attribute("data-toll-rate") {
            self.set_toll(field);
        } else if field.has_attribute("data-room-tax") {
            self.set_room_tax(field);
        } else if field.has_attribute("data-utility-board") {
            self.use_utility_board(field);
        } else if field.has_attribute("data-water-price") {
            self.set_water_price(field);
        } else if field.has_attribute("data-water-share") {
            self.set_firm_share(field, "water");
        } else if field.has_attribute("data-sewage-price") {
            self.set_sewage_price(field);
        } else if field.has_attribute("data-water-reuse") {
            let on = match page::value_of(field).as_str() {
                "reclaim" => true,
                "discharge" => false,
                _ => return false,
            };
            self.city.set_water_reuse(on);
            self.edited();
            self.show_bonds();
            self.say(
                if on {
                    "Plants will reclaim treated wastewater from the next pass."
                } else {
                    "Plants will discharge treated wastewater from the next pass."
                },
                Mood::Good,
            );
        } else if field.has_attribute("data-sewage-share") {
            self.set_firm_share(field, "sewage");
        } else if field.has_attribute("data-apprentices") {
            self.pay_for_apprentices(field);
        } else if field.has_attribute("data-recruiting") {
            self.recruit(field);
        } else if field.has_attribute("data-promoted") {
            self.promote_trade(field);
        } else if field.has_attribute("data-pensions") {
            self.promise_pensions(field);
        } else if field.has_attribute("data-pension-fund") {
            self.save_for_pensions(field);
        } else if field.has_attribute("data-subsidy-share")
            || field.has_attribute("data-subsidy-trade")
        {
            self.set_support(field);
        } else if field.has_attribute("data-profit-tax") {
            self.set_profit_rate(field);
        } else if field.has_attribute("data-profit-relief") {
            self.set_profit_relief(field);
        } else if field.has_attribute("data-cooling-centers") {
            self.set_cooling_centers(field);
        } else if field.has_attribute("data-clean-power") {
            self.set_clean_power(field);
        } else if field.has_attribute("data-water-saving") {
            self.set_water_saving(field);
        } else if field.has_attribute("data-storm-crews") {
            self.set_storm_crews(field);
        } else if field.has_attribute("data-flood-barriers") {
            self.set_flood_barriers(field);
        } else if field.has_attribute("data-flood-insurance") {
            self.set_flood_insurance(field);
        } else if field.has_attribute("data-rebuilding") || field.has_attribute("data-rebuilt") {
            self.plan_rebuilding();
        } else if field.has_attribute("data-emission-tax") {
            self.tax_emissions(field);
        } else if field.has_attribute("data-factory-filters") {
            self.require_filters(field);
        } else if field.has_attribute("data-building-code") {
            self.require_strong_buildings(field);
        } else if field.has_attribute("data-safer-buildings") {
            self.prepare_buildings(field);
        } else if field.has_attribute("data-inspections") || field.has_attribute("data-strictness")
        {
            self.plan_inspections();
        } else if field.has_attribute("data-rent-assistance") {
            self.set_rent_assistance(field);
        } else if field.has_attribute("data-rent-limit") {
            self.limit_rents(field);
        } else if field.has_attribute("data-families") {
            self.support_families(field);
        } else if field.has_attribute("data-minimum-wage") {
            self.set_minimum_wage(field);
        } else if field.has_attribute("data-evictions") {
            self.rule_evictions(field);
        } else if field.has_attribute("data-flu-distance") {
            self.keep_distance(field);
        } else if field.has_attribute("data-laboratory") {
            self.run_laboratory(field);
        } else if field.has_attribute("data-vaccinations") {
            self.set_vaccinations(field);
        } else if field.has_attribute("data-catch-up") {
            let offered = page::value_of(field) == OFFERED;
            self.city.offer_catch_up(offered);
            self.edited();
            self.show_mood();
            self.say(
                if offered {
                    "Schools will offer catch-up lessons."
                } else {
                    "Schools will stop offering catch-up lessons."
                },
                Mood::Good,
            );
        } else if field.has_attribute("data-school-buses") {
            self.run_school_buses(field);
        } else if field.has_attribute("data-meals") {
            self.set_meals(field);
        } else if field.has_attribute("data-court-bench") {
            if let Some(bench) = justice::parse_bench(&page::value_of(field)) {
                self.city.staff_court(bench);
                self.edited();
                self.show_mood();
                self.say(&justice::court_status(&self.city), Mood::Good);
            }
        } else if field.has_attribute("data-sentence") {
            self.set_sentence(field);
        } else if field.has_attribute("data-checkups") {
            self.set_checkups(field);
        } else if field.has_attribute("data-park-lights") {
            self.light_parks(field);
        } else if field.has_attribute("data-deadlines") {
            self.set_deadlines(field);
        } else if field.has_attribute("data-wells") {
            self.drill_wells(field);
        } else if field.has_attribute("data-step-free") {
            self.build_step_free(field);
        } else if field.has_attribute("data-street-trees") {
            self.plant_street_trees(field);
        } else if field.has_attribute("data-reserve-fund") {
            self.set_reserve_fund(field);
        } else if field.has_attribute("data-medicines") {
            self.pay_medicines(field);
        } else if field.has_attribute("data-opening-hours") {
            self.set_opening_hours(field);
        } else if field.has_attribute("data-hearings") {
            self.hold_hearings(field);
        } else if field.has_attribute("data-hotel-pricing") {
            let seasonal = match page::value_of(field).as_str() {
                "fixed" => false,
                "seasonal" => true,
                _ => return false,
            };
            self.city.set_seasonal_pricing(seasonal);
            self.edited();
            self.show_bonds();
            self.say(
                if seasonal {
                    "Hotels now offer lower winter rates and higher summer rates."
                } else {
                    "Hotels now charge the same room price year-round."
                },
                Mood::Good,
            );
        } else if field.has_attribute("data-winter-market") {
            self.hold_winter_market(field);
        } else if field.has_attribute("data-advertising") {
            self.advertise(field);
        } else if field.has_attribute("data-room-limit") {
            self.limit_rooms(field);
        } else if field.has_attribute("data-culture") {
            self.fund_culture(field);
        } else if field.has_attribute("data-community") {
            self.support_groups(field);
        } else if field.has_attribute("data-family-doctors") {
            self.pay_family_doctors(field);
        } else if field.has_attribute("data-specialist-referrals") {
            self.choose_specialist_referrals(field);
        } else if field.has_attribute("data-counselors") {
            self.pay_counselors(field);
        } else if field.has_attribute("data-auditors") {
            self.pay_auditors(field);
        } else if field.has_attribute("data-books") {
            self.publish_books(field);
        } else {
            return false;
        }
        true
    }

    fn set_tax(&mut self, zone: &str, field: &Element) {
        let mut rates = *self.city.taxes().rates();
        let rate = match zone {
            "residential" => &mut rates.residential,
            "commercial" => &mut rates.commercial,
            _ => &mut rates.industrial,
        };
        let typed = page::number_of(field);
        if typed.is_finite() {
            *rate = (typed / 100.0).clamp(0.0, 0.25);
        }
        let mut text = percent(*rate);
        match self.city.set_taxes(rates) {
            Ok(()) => {
                self.edited();
                self.show_bonds();
            }
            Err(why) => {
                self.say(&elections::why_not_taxed(&self.city, why), Mood::Bad);
                let rates = rates_by_name(self.city.taxes().rates());
                let own = rates.into_iter().find(|it| it.0 == zone);
                text = own.map_or(text, |it| percent(it.1));
            }
        }
        page::set_value_of(field, &text);
        if is_comparing() {
            self.reset_taxes("");
        }
    }

    fn fund(&mut self, name: &str, field: &Element) {
        let Some(department) = department(name) else {
            return;
        };
        let typed = page::number_of(field);
        if !typed.is_finite() {
            let funding = self.city.services().funding(department);
            page::set_value_of(field, &plain(funding));
            return;
        }
        let funding = plain(self.city.set_funding(department, typed));
        self.edited();
        page::set_value_of(field, &funding);
        if self.panel.as_deref() == Some("budget") {
            self.show_reserve();
        }
        self.say(&format!("{name} funding set to {funding}%."), Mood::Good);
    }

    fn set_toll(&mut self, field: &Element) {
        let text = page::value_of(field);
        let Ok(rate) = text.parse::<f64>() else {
            return;
        };
        let result = self.city.set_toll_rate(rate);
        let result =
            result.map(|()| format!("Travelers in cars now pay ${text} at each toll point."));
        self.edited();
        self.tell(result.map_err(|_| "Toll rejected"));
    }

    fn pay_auditors(&mut self, field: &Element) {
        let is_paid = page::value_of(field) == PAID;
        self.city.pay_auditors(is_paid);
        self.edited();
        self.show_mood();
        let text = if is_paid {
            "Auditors look at the books of the city each month."
        } else {
            "Nobody but newspapers looks for fraud."
        };
        self.say(text, Mood::Good);
    }

    fn publish_books(&mut self, field: &Element) {
        let is_public = page::value_of(field) == PUBLIC;
        self.city.publish_books(is_public);
        self.edited();
        self.show_newspapers();
        let text = if is_public {
            "Everyone can read the books of the city now."
        } else {
            "The city no longer publishes its books."
        };
        self.say(text, Mood::Good);
    }

    fn keep_distance(&mut self, field: &Element) {
        let Some(distance) = flu::of_rule(&page::value_of(field)) else {
            return;
        };
        self.city.keep_distance(distance);
        self.edited();
        self.show_mood();
        let text = match distance {
            Distance::None => "Nothing closes because of the flu.",
            Distance::Schools => "Schools close while many have the flu.",
            Distance::SchoolsAndWork => {
                "Schools close and people work at home while many have the flu."
            }
        };
        self.say(text, Mood::Good);
    }

    fn pay_for_apprentices(&mut self, field: &Element) {
        let are_paid = page::value_of(field) == "paid";
        self.city.pay_for_apprentices(are_paid);
        self.edited();
        self.show_panel();
        self.say(apprentices::chosen(are_paid), Mood::Good);
    }
    fn recruit(&mut self, field: &Element) {
        let recruits = page::value_of(field) == "help";
        self.city.recruit(recruits);
        self.edited();
        self.show_panel();
        self.say(recruiting::chosen(recruits), Mood::Good);
    }
    fn promote_trade(&mut self, field: &Element) {
        let Some(sector) = specialties::of_choice(&page::value_of(field)) else {
            return;
        };
        self.city.promote_trade(sector);
        self.edited();
        self.show_panel();
        self.say(&specialties::status(&self.city), Mood::Good);
    }

    fn promise_pensions(&mut self, field: &Element) {
        let is_promised = page::value_of(field) == PROMISED;
        self.city.promise_pensions(is_promised);
        self.edited();
        self.show_mood();
        let text = if is_promised {
            "City staff earn pensions from now on."
        } else {
            "City staff earn no more pensions. What they earned stays theirs."
        };
        self.say(text, Mood::Good);
    }

    fn save_for_pensions(&mut self, field: &Element) {
        let Some(set_aside) = pensions::of_choice(&page::value_of(field)) else {
            return;
        };
        self.city.save_for_pensions(set_aside);
        self.edited();
        self.show_mood();
        self.say("The pension fund changes with the next bill.", Mood::Good);
    }

    fn run_laboratory(&mut self, field: &Element) {
        let runs = page::value_of(field) == "run";
        self.city.run_laboratory(runs);
        self.edited();
        self.show_mood();
        let text = if runs {
            "A laboratory now looks for the flu, for a price each month."
        } else {
            "Nobody looks for the flu any more."
        };
        self.say(text, Mood::Good);
    }

    fn set_vaccinations(&mut self, field: &Element) {
        let offered = page::value_of(field) == OFFERED;
        self.city.offer_vaccinations(offered);
        self.edited();
        self.show_mood();
        let text = if offered {
            "Clinics and hospitals vaccinate people each autumn and winter."
        } else {
            "The city no longer pays for vaccinations."
        };
        self.say(text, Mood::Good);
    }

    fn run_school_buses(&mut self, field: &Element) {
        let has_buses = page::value_of(field) == OFFERED;
        self.city.run_school_buses(has_buses);
        self.edited();
        self.show_mood();
        let text = if has_buses {
            "Buses bring all pupils to school."
        } else {
            "The city no longer runs school buses."
        };
        self.say(text, Mood::Good);
    }

    fn set_meals(&mut self, field: &Element) {
        let offered = page::value_of(field) == OFFERED;
        self.city.offer_meals(offered);
        self.edited();
        self.show_mood();
        let text = if offered {
            "All pupils get a free meal at school."
        } else {
            "The city no longer pays for meals at schools."
        };
        self.say(text, Mood::Good);
    }

    fn set_sentence(&mut self, field: &Element) {
        let Some(sentence) = justice::of_choice(&page::value_of(field)) else {
            return;
        };
        self.city.choose_sentence(sentence);
        self.edited();
        self.show_mood();
        self.say(&justice::rule(sentence), Mood::Good);
    }

    fn set_deadlines(&mut self, field: &Element) {
        let are_set = page::value_of(field) == "half";
        self.city.set_deadlines(are_set);
        self.edited();
        self.show_mood();
        self.say(deadlines::chosen(are_set), Mood::Good);
    }

    fn light_parks(&mut self, field: &Element) {
        let are_lit = page::value_of(field) == "lit";
        self.city.light_parks(are_lit);
        self.edited();
        self.show_mood();
        self.say(park_lights::chosen(are_lit), Mood::Good);
    }

    fn drill_wells(&mut self, field: &Element) {
        let has_wells = page::value_of(field) == "deep";
        self.city.drill_wells(has_wells);
        self.edited();
        self.show_mood();
        self.say(groundwater::chosen(has_wells), Mood::Good);
    }

    fn build_step_free(&mut self, field: &Element) {
        let is_built = page::value_of(field) == "built";
        self.city.build_step_free(is_built);
        self.edited();
        self.show_mood();
        self.say(step_free::chosen(is_built), Mood::Good);
    }

    fn plant_street_trees(&mut self, field: &Element) {
        let are_planted = page::value_of(field) == "planted";
        self.city.plant_street_trees(are_planted);
        self.edited();
        self.show_mood();
        self.say(street_trees::chosen(are_planted), Mood::Good);
    }

    fn show_road_appropriation(&self) {
        page::write(
            "[data-road-appropriation-status]",
            &road_appropriation::status(&self.city),
        );
    }

    fn apply_road_appropriation(&mut self) {
        let result =
            road_appropriation::parse_limit(&page::value(ROAD_APPROPRIATION)).and_then(|limit| {
                self.city
                    .set_road_appropriation(limit)
                    .map_err(road_appropriation::why_not)
            });
        let message = match result {
            Ok(()) => {
                self.edited();
                page::set_value(ROAD_APPROPRIATION, &road_appropriation::choice(&self.city));
                self.show_road_appropriation();
                "Road construction limit saved."
            }
            Err(why) => why,
        };
        page::write(ROAD_APPROPRIATION_FEEDBACK, message);
    }

    fn set_reserve_fund(&mut self, field: &Element) {
        let Ok(months) = page::value_of(field).parse() else {
            return;
        };
        let Ok(freed) = self.city.set_reserve_fund(months) else {
            return;
        };
        self.edited();
        self.show_bonds();
        self.show_books();
        let text = reserve_fund::chosen(&self.city, freed);
        self.say(&text, Mood::Good);
    }

    fn pay_medicines(&mut self, field: &Element) {
        let are_paid = page::value_of(field) == "paid";
        self.city.pay_medicines(are_paid);
        self.edited();
        self.show_mood();
        self.say(medicines::chosen(are_paid), Mood::Good);
    }

    fn set_opening_hours(&mut self, field: &Element) {
        let Some(hours) = nightlife::choice(&page::value_of(field)) else {
            return;
        };
        self.city.set_opening_hours(hours);
        self.edited();
        self.show_mood();
        self.say(nightlife::chosen(hours), Mood::Good);
    }

    fn hold_hearings(&mut self, field: &Element) {
        let are_held = page::value_of(field) == "held";
        self.city.hold_hearings(are_held);
        self.edited();
        self.show_mood();
        self.say(hearings::chosen(are_held), Mood::Good);
    }

    fn advertise(&mut self, field: &Element) {
        let Some(reach) = advertising::choice(&page::value_of(field)) else {
            return;
        };
        self.city.advertise(reach);
        self.edited();
        self.show_bonds();
        self.say(advertising::chosen(reach), Mood::Good);
    }

    fn limit_rooms(&mut self, field: &Element) {
        let Ok(limit) = page::value_of(field).parse() else {
            return;
        };
        if self.city.limit_rooms(limit).is_err() {
            return;
        }
        self.edited();
        self.show_bonds();
        self.say(&crowds::chosen(limit), Mood::Good);
    }

    fn hold_winter_market(&mut self, field: &Element) {
        let is_held = page::value_of(field) == "held";
        self.city.hold_winter_market(is_held);
        self.edited();
        self.show_bonds();
        self.say(seasons::chosen(is_held), Mood::Good);
    }

    fn fund_culture(&mut self, field: &Element) {
        let Some(funding) = culture::choice(&page::value_of(field)) else {
            return;
        };
        self.city.fund_culture(funding);
        self.edited();
        self.show_mood();
        self.say(culture::chosen(funding), Mood::Good);
    }

    fn support_groups(&mut self, field: &Element) {
        let value = page::value_of(field);
        let mut all = SUPPORTS.into_iter();
        let Some(support) = all.find(|&it| community::name(it) == value) else {
            return;
        };
        self.city.support_groups(support);
        self.edited();
        self.show_mood();
        self.say(community::chosen(support), Mood::Good);
    }

    fn pay_family_doctors(&mut self, field: &Element) {
        let are_paid = page::value_of(field) == "paid";
        self.city.pay_family_doctors(are_paid);
        self.edited();
        self.show_mood();
        self.say(family_doctors::chosen(are_paid), Mood::Good);
    }

    fn choose_specialist_referrals(&mut self, field: &Element) {
        let offered = page::value_of(field) == OFFERED;
        self.city.choose_specialist_referrals(offered);
        self.edited();
        self.show_mood();
        self.say(family_doctors::referrals_chosen(offered), Mood::Good);
    }

    fn pay_counselors(&mut self, field: &Element) {
        let is_paid = page::value_of(field) == OFFERED;
        self.city.pay_counselors(is_paid);
        self.edited();
        self.show_mood();
        self.say(&counselors::chosen(is_paid), Mood::Good);
    }

    fn set_checkups(&mut self, field: &Element) {
        let offered = page::value_of(field) == OFFERED;
        self.city.offer_checkups(offered);
        self.edited();
        self.show_mood();
        let text = if offered {
            "Clinics and hospitals check all residents near them."
        } else {
            "The city no longer pays for check-ups."
        };
        self.say(text, Mood::Good);
    }

    fn set_water_saving(&mut self, field: &Element) {
        let saves = page::value_of(field) == SAVING;
        self.city.save_water(saves);
        self.edited();
        self.show_mood();
        let text = if saves {
            "Everyone has to save water now."
        } else {
            "Nobody has to save water."
        };
        self.say(text, Mood::Good);
    }

    fn set_storm_crews(&mut self, field: &Element) {
        let on_call = page::value_of(field) == ON_CALL;
        self.city.put_crews_on_call(on_call);
        self.edited();
        self.show_mood();
        let text = if on_call {
            "Crews stand by in storms from now on."
        } else {
            "No crews stand by in storms."
        };
        self.say(text, Mood::Good);
    }

    fn set_flood_barriers(&mut self, field: &Element) {
        let on_call = page::value_of(field) == ON_CALL;
        self.city.put_up_flood_barriers(on_call);
        self.edited();
        self.show_mood();
        let text = if on_call {
            "Barriers are put up in floods from now on."
        } else {
            "No barriers are put up in floods."
        };
        self.say(text, Mood::Good);
    }

    fn set_flood_insurance(&mut self, field: &Element) {
        let (cover, text) = match page::value_of(field).as_str() {
            "half" => (Cover::Half, "half of the damage of floods"),
            "full" => (Cover::Full, "all damage of floods"),
            _ => (Cover::None, ""),
        };
        self.city.insure_against_floods(cover);
        self.edited();
        self.show_mood();
        let text = match self.city.flood_insurance().coming() {
            _ if cover == Cover::None => "Buildings are not insured against floods.".to_owned(),
            Some((_, tick)) => format!(
                "Insurers will cover {text} in {} ticks.",
                tick - self.city.tick
            ),
            None => format!("Insurers cover {text}."),
        };
        self.say(&text, Mood::Good);
    }

    fn plan_rebuilding(&mut self) {
        let (first, who) = match page::value(REBUILDING).as_str() {
            "homes" => (Some(First::Homes), "homes first"),
            "firms" => (Some(First::Firms), "firms first"),
            _ => (None, ""),
        };
        let stronger = page::value(REBUILT) == STRONGER;
        self.city.plan_reconstruction(first, stronger);
        self.edited();
        self.show_mood();
        let text = if first.is_none() {
            "The city does not repair what floods and earthquakes damage.".to_owned()
        } else if stronger {
            format!(
                "The city repairs what floods and earthquakes damage, {who}, and makes it stronger."
            )
        } else {
            format!("The city repairs what floods and earthquakes damage, {who}.")
        };
        self.say(&text, Mood::Good);
    }

    fn tax_emissions(&mut self, field: &Element) {
        let Some(rate) = emission_tax::of_choice(&page::value_of(field)) else {
            return;
        };
        self.city.tax_emissions(rate);
        self.edited();
        self.show_mood();
        let text = if rate == EmissionRate::None {
            "Factories pay nothing for dirty air.".to_owned()
        } else {
            let rate = emission_tax::choice(rate);
            format!("Factories pay a {rate} tax for dirty air.")
        };
        self.say(&text, Mood::Good);
    }

    fn require_filters(&mut self, field: &Element) {
        let required = page::value_of(field) == "filters";
        self.city.require_factory_filters(required);
        self.edited();
        self.show_mood();
        let text = if required {
            "Factories have to filter what they emit."
        } else {
            "Factories do not need filters."
        };
        self.say(text, Mood::Good);
    }

    fn require_strong_buildings(&mut self, field: &Element) {
        let is_strict = page::value_of(field) == "strict";
        self.city.require_strong_buildings(is_strict);
        self.edited();
        self.show_mood();
        let text = if is_strict {
            "New buildings have to be stronger."
        } else {
            "New buildings are built as before."
        };
        self.say(text, Mood::Good);
    }

    fn prepare_buildings(&mut self, field: &Element) {
        let prepares = page::value_of(field) == "safer";
        self.city.prepare_buildings(prepares);
        self.edited();
        self.show_mood();
        let text = if prepares {
            "Crews make old buildings safer."
        } else {
            "Crews leave old buildings as they are."
        };
        self.say(text, Mood::Good);
    }

    fn plan_inspections(&mut self) {
        let visits = inspections::visits_of(&page::value(INSPECTIONS));
        let strictness = inspections::strictness_of(&page::value(STRICTNESS));
        let (Some(visits), Some(strictness)) = (visits, strictness) else {
            return;
        };
        self.city.plan_inspections(visits, strictness);
        self.edited();
        self.show_mood();
        let text = if visits == Visits::None {
            "Nobody inspects buildings."
        } else {
            "Inspectors check buildings from the next month on."
        };
        self.say(text, Mood::Good);
    }

    fn set_cooling_centers(&mut self, field: &Element) {
        let open = page::value_of(field) == OPEN;
        self.city.open_cooling_centers(open);
        self.edited();
        self.show_mood();
        let text = if open {
            "Public buildings open as cooling centers in heat waves."
        } else {
            "Cooling centers stay closed."
        };
        self.say(text, Mood::Good);
    }

    fn set_room_tax(&mut self, field: &Element) {
        let Ok(tax) = page::value_of(field).parse::<u32>() else {
            return;
        };
        let result = match self.city.set_room_tax(tax) {
            Err(_) => Err("Room tax rejected"),
            Ok(()) if tax == 0 => Ok("Guests of hotels pay no tax now.".to_owned()),
            Ok(()) => Ok(format!("Guests of hotels now pay ${tax} each week.")),
        };
        self.edited();
        self.show_bonds();
        self.tell(result);
    }

    /// The board changes prices while players look at them.
    fn show_board(&self) {
        let has_board = self.city.utility_board().is_there();
        page::set_value(
            "[data-utility-board]",
            if has_board { BOARD } else { "mayor" },
        );
        page::set_disabled("[data-water-price]", has_board);
        page::set_disabled("[data-sewage-price]", has_board);
        if has_board {
            let price = self.city.water_charges().price();
            page::set_value("[data-water-price]", &plain(price));
            let price = self.city.sewage_charges().price();
            page::set_value("[data-sewage-price]", &plain(price));
        }
    }

    fn use_utility_board(&mut self, field: &Element) {
        let is_wanted = page::value_of(field) == BOARD;
        let result = self.city.use_utility_board(is_wanted);
        self.edited();
        self.show_bonds();
        let result = result.map(|()| utility_board::chosen(is_wanted).to_owned());
        self.tell(result.map_err(utility_board::why_not));
    }

    fn set_water_price(&mut self, field: &Element) {
        let Ok(price) = page::value_of(field).parse::<f64>() else {
            return;
        };
        let result = match self.city.set_water_price(price) {
            Err(_) => Err("Water price rejected"),
            Ok(()) if price == 0.0 => Ok("Water is now free.".to_owned()),
            Ok(()) => Ok(format!("Homes now pay ${price:.2} for each unit of water.")),
        };
        self.edited();
        self.show_bonds();
        self.tell(result);
    }

    fn set_firm_share(&mut self, field: &Element, what: &str) {
        let Ok(share) = page::value_of(field).parse::<f64>() else {
            return;
        };
        let result = match what {
            "water" => self.city.set_water_share(share),
            _ => self.city.set_sewage_share(share),
        };
        self.edited();
        self.show_bonds();
        self.tell(match result {
            Ok(()) => Ok(tariffs::chosen(share, what)),
            Err(_) => Err("Price for firms rejected"),
        });
    }

    fn set_sewage_price(&mut self, field: &Element) {
        let Ok(price) = page::value_of(field).parse::<f64>() else {
            return;
        };
        let result = match self.city.set_sewage_price(price) {
            Err(_) => Err("Sewage price rejected"),
            Ok(()) if price == 0.0 => Ok("Sewage is now free.".to_owned()),
            Ok(()) => Ok(format!(
                "Homes now pay ${price:.2} for each unit of sewage."
            )),
        };
        self.edited();
        self.show_bonds();
        self.tell(result);
    }

    fn set_support(&mut self, field: &Element) {
        let now = self.city.subsidies().support();
        let value = page::value_of(field);
        let (share, trade) = if field.has_attribute("data-subsidy-share") {
            (value.parse().ok(), Some(now.trade()))
        } else {
            (Some(now.share()), subsidies::of_choice(&value))
        };
        let support = share
            .zip(trade)
            .and_then(|(share, trade)| Support::new(share, trade).ok());
        let result = match support {
            None => Err("Subsidies rejected"),
            Some(support) => {
                self.city.support_firms(support);
                let who = subsidies::who(support.trade());
                Ok(if support.share() == 0.0 {
                    "The city pays nothing to firms.".to_owned()
                } else {
                    format!(
                        "The city pays {}% of the wages of {who}.",
                        percent(support.share())
                    )
                })
            }
        };
        self.edited();
        self.show_bonds();
        self.tell(result);
    }

    fn set_profit_rate(&mut self, field: &Element) {
        let Ok(share) = page::value_of(field).parse::<f64>() else {
            return;
        };
        let spares_new = self.city.profit_tax().rate().spares_new();
        let text = if share == 0.0 {
            "Firms pay no tax on profits.".to_owned()
        } else {
            format!("Firms pay {}% of their profits.", percent(share))
        };
        self.set_profit_tax(share, spares_new, text);
    }

    fn set_profit_relief(&mut self, field: &Element) {
        let spares_new = page::value_of(field) == SPARED;
        let share = self.city.profit_tax().rate().share();
        let text = if spares_new {
            "New firms pay no profit tax at first."
        } else {
            "New firms pay profit tax like all others."
        };
        self.set_profit_tax(share, spares_new, text.to_owned());
    }

    fn set_profit_tax(&mut self, share: f64, spares_new: bool, text: String) {
        let result = match ProfitRate::new(share, spares_new) {
            Err(_) => Err("Profit tax rejected"),
            Ok(rate) => {
                self.city.set_profit_tax(rate);
                Ok(text)
            }
        };
        self.edited();
        self.show_bonds();
        self.tell(result);
    }

    fn set_parking(&mut self, field: &Element) {
        let text = page::value_of(field);
        let Ok(rate) = text.parse::<f64>() else {
            return;
        };
        let result = match self.city.set_meter_rate(rate) {
            Err(_) => Err("Parking rate rejected"),
            Ok(()) if rate == 0.0 => Ok("Parking is now free citywide.".to_owned()),
            Ok(()) => Ok(format!("Parking meters set to {text}× the standard rate.")),
        };
        self.edited();
        self.tell(result);
    }
}
