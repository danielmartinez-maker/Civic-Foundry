//! The panel for the city's money, and what parking costs.

use std::str::FromStr;

use prism_city::rescue::Condition;
use prism_city::services::Department;
use prism_domain::compat::city_save::ByZone;
use prism_domain::js_math::round;
use prism_game::numbers::{grouped, plain};
use prism_game::panels::{
    advertising, bonds, budget, credit_history, crowds, elections, neighbors, pensions, profit_tax,
    renewal_budget, rescue, reserve_fund, road_appropriation, room_tax, seasons, sewage, subsidies,
    tariffs, utility_board, water,
};
use prism_game::settings::{SETTINGS, Setting};
use web_sys::{Element, HtmlDetailsElement, HtmlInputElement};

use crate::app::App;
use crate::hud::Mood;
use crate::page;

const ZONES: [&str; 3] = ["residential", "commercial", "industrial"];
const COMPARISON: &str = "[data-tax-scenario]";
const STATUS: &str = "[data-tax-scenario-status]";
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

/// What a field sets, if it is one of [`SETTINGS`].
pub fn setting(field: &Element) -> Option<&'static Setting> {
    let mut all = SETTINGS.iter();
    all.find(|it| field.has_attribute(&it.attribute()))
}

impl App {
    /// Sets the fields to what the city has.
    pub fn show_rates(&self) {
        for it in SETTINGS {
            page::set_value(&format!("[{}]", it.attribute()), (it.now)(&self.city));
        }
        page::set_value(ROAD_APPROPRIATION, &road_appropriation::choice(&self.city));
        page::write(ROAD_APPROPRIATION_FEEDBACK, "");
        for (zone, rate) in rates_by_name(self.city.taxes().rates()) {
            page::set_value(&format!(r#"[data-tax="{zone}"]"#), &percent(rate));
        }
        self.show_service_budgets();
        self.show_speed();
    }

    fn show_service_budgets(&self) {
        for input in page::all::<HtmlInputElement>("[data-service-budget]") {
            let name = input.get_attribute("data-service-budget");
            if let Some(department) = name.and_then(|it| department(&it)) {
                input.set_value(&plain(self.city.services().funding(department)));
            }
        }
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
        page::write(
            "[data-social-tariff-status]",
            &tariffs::of_low_incomes(city),
        );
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
        page::write(
            "[data-renewal-budget-status]",
            &renewal_budget::status(city),
        );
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
            "extend-bond" => {
                let number = button.get_attribute("data-bond");
                let Some(number) = number.and_then(|it| it.parse().ok()) else {
                    return true;
                };
                let result = self.city.extend_bond(number);
                let result = result.map(|it| bonds::extended(number, &it));
                self.tell(result.map_err(|why| bonds::why_not_extended(&self.city, why)));
                page::focus("[data-bond-amount]");
            }
            "accept-rescue" | "accept-rescue-saving" => {
                let condition = if action == "accept-rescue" {
                    Condition::Taxes
                } else {
                    Condition::Services
                };
                let result = self.city.accept_rescue(condition);
                let result = result.map(|it| format!("The region lends ${}.", grouped(it, 0, 0)));
                self.tell(result.map_err(|why| rescue::why_not(&self.city, why)));
                // The region raises low rates, or lowers budgets.
                self.reset_taxes("");
                self.show_service_budgets();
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

    /// Whether a field was for the whole city.
    pub fn setting_changed(&mut self, field: &Element) -> bool {
        if let Some(zone) = field.get_attribute("data-tax") {
            self.set_tax(&zone, field);
        } else if let Some(name) = field.get_attribute("data-service-budget") {
            self.fund(&name, field);
        } else if let Some(it) = setting(field) {
            let answer = it.set(&mut self.city, &page::value_of(field));
            page::set_value_of(field, (it.now)(&self.city));
            if let Some(answer) = answer {
                self.edited();
                self.show_panel();
                self.show_bonds();
                self.show_books();
                self.tell(answer);
            }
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

    /// The board changes prices while players look at them.
    fn show_board(&self) {
        let has_board = self.city.utility_board().is_there();
        for it in SETTINGS {
            if let "water-price" | "water-fee" | "sewage-price" = it.field {
                let field = format!("[{}]", it.attribute());
                page::set_disabled(&field, has_board);
                page::set_value(&field, (it.now)(&self.city));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_offers_each_option_of_each_setting() {
        let page = include_str!("page.html");
        for it in SETTINGS {
            let attribute = it.attribute();
            let is_there = |tag: &&str| tag.split_whitespace().any(|word| word == attribute);
            let fields: Vec<_> = page
                .split("<select")
                .skip(1)
                .filter(|select| select.split('>').next().is_some_and(|tag| is_there(&tag)))
                .collect();
            let [field] = fields[..] else {
                panic!("{attribute} is there {} times", fields.len());
            };
            let options = field.split("</select>").next().unwrap_or_default();
            let options = options.split("value=\"").skip(1);
            let options: Vec<_> = options.filter_map(|it| it.split('"').next()).collect();
            assert_eq!(options, it.options, "{attribute}");
        }
    }
}
