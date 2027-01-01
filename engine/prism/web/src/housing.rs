//! The panel for homes and those who live there.

use prism_domain::compat::city_save::SavedPolicy;
use prism_domain::js_math::round;
use prism_game::inspect::public_homes;
use prism_game::numbers::plain;
use prism_game::panels::housing::{self, Sample};
use prism_game::panels::{
    evictions, family_allowance, finance, minimum_wage, mobility, people, policy, rent_assistance,
    rent_limit, stress, wealth,
};
use web_sys::{HtmlDetailsElement, HtmlInputElement};

use crate::app::App;
use crate::page;

const PIN: &str = r#"[data-testid="pin-housing-baseline"]"#;
const CLEAR: &str = r#"[data-testid="clear-housing-baseline"]"#;
const STATUS: &str = r#"[data-testid="housing-comparison-status"]"#;
const COMPARISON: &str = r#"[data-testid="housing-comparison"]"#;
const POLICY_STATUS: &str = "[data-policy-status]";

fn policy_field(name: &str) -> String {
    format!(r#"[data-policy="{name}"]"#)
}

impl App {
    pub fn show_housing(&mut self) {
        let html = housing::html(&self.city);
        page::write_html(r#"[data-testid="land-housing-panel"]"#, &html);
        let html = people::html(&self.city);
        page::write_html(r#"[data-testid="households-people-panel"]"#, &html);
        let html = wealth::html(&self.city);
        page::write_html("[data-wealth]", &html);
        let html = mobility::html(&self.city);
        page::write_html("[data-mobility]", &html);
        let html = stress::html(&self.city);
        page::write_html("[data-stress]", &html);
        let html = finance::html(&self.city);
        page::write_html(r#"[data-testid="real-estate-finance-panel"]"#, &html);
        self.refresh_crew_dispatch();
        page::write("[data-rent-status]", &rent_assistance::status(&self.city));
        page::write(
            "[data-public-rent-status]",
            &public_homes::rent_status(&self.city),
        );
        page::write("[data-rent-limit-status]", &rent_limit::status(&self.city));
        let status = minimum_wage::status(&self.city);
        page::write("[data-minimum-wage-status]", &status);
        let html = minimum_wage::html(&self.city);
        page::write_html("[data-minimum-wage-effects]", &html);
        let status = family_allowance::status(&self.city);
        page::write("[data-families-status]", &status);
        let html = family_allowance::html(&self.city);
        page::write_html("[data-families-effects]", &html);
        page::write("[data-evictions-status]", &evictions::status(&self.city));
        self.show_mortgage_collateral();
        self.compare_housing();
    }

    pub fn show_crew_dispatch(&self) {
        page::write_html(
            "[data-crew-dispatch-content]",
            &finance::crew_dispatch_html(&self.city),
        );
    }

    /// An open dispatch calendar follows individual crew releases and paused edits, not
    /// just the round at which the rest of Housing is refreshed.
    pub fn refresh_crew_dispatch(&self) {
        if page::find::<HtmlDetailsElement>("[data-crew-dispatch]")
            .is_some_and(|details| details.open())
        {
            self.show_crew_dispatch();
        }
    }

    /// The off option skips all loan and appraisal work.
    pub fn show_mortgage_collateral(&self) {
        use prism_city::property::mortgages::collateral::PriceCase;
        use prism_game::panels::collateral;

        let case = match page::value("[data-mortgage-case]").as_str() {
            "current" => Some(PriceCase::Current),
            "down10" => Some(PriceCase::DownTen),
            "down20" => Some(PriceCase::DownTwenty),
            _ => None,
        };
        let report = case.map_or_else(String::new, |case| {
            collateral::html(
                &self
                    .city
                    .property()
                    .mortgages
                    .collateral(self.city.market(), case),
            )
        });
        page::write_html(r#"[data-testid="mortgage-stress-results"]"#, &report);
    }

    /// Shows the form for policies with those of the city.
    pub fn show_policy(&self) {
        page::write_html("[data-policy-host]", &policy::html(self.city.policy()));
    }

    fn compare_housing(&self) {
        if let Some(before) = &self.baseline {
            let changes = before.changes_html(&Sample::of(&self.city));
            page::write_html(COMPARISON, &changes);
        }
    }

    pub fn forget_housing(&mut self, message: &str) {
        self.baseline = None;
        page::write_html(COMPARISON, "");
        page::write(STATUS, message);
        page::write(PIN, "Pin baseline");
        page::set_disabled(CLEAR, true);
    }

    /// Whether a button was for housing.
    pub fn housing_click(&mut self, name: &str, action: &str) -> bool {
        if name == "pin-housing-baseline" {
            let sample = Sample::of(&self.city);
            let tick = sample.tick;
            page::write(
                STATUS,
                &format!(
                    "Baseline pinned at tick {tick}. This comparison is kept for this city session only."
                ),
            );
            page::write(PIN, "Replace baseline");
            page::set_disabled(CLEAR, false);
            self.baseline = Some(sample);
            self.compare_housing();
        } else if name == "clear-housing-baseline" {
            self.forget_housing("Baseline cleared. Pin another baseline to compare changes.");
            page::focus(PIN);
        } else if action == "apply-development-policy" {
            self.apply_policy();
        } else {
            return false;
        }
        true
    }

    fn apply_policy(&mut self) {
        let fields = r#"[data-testid="development-policy-controls"] input"#;
        for field in page::all::<HtmlInputElement>(fields) {
            let reason = if !field.value_as_number().is_finite() {
                "A number is required for every development policy field.".to_owned()
            } else if !field.check_validity() {
                field.validation_message().unwrap_or_default()
            } else {
                continue;
            };
            page::write(POLICY_STATUS, &reason);
            page::focus_on(&field);
            return;
        }
        let share = |name| page::number(&policy_field(name)) / 100.0;
        let bonus = page::value(&policy_field("densityBonus"));
        let policy = SavedPolicy {
            density_bonus: if bonus == "1" { 1.0 } else { 0.0 },
            affordable_housing_share: share("affordableHousingShare"),
            development_fee_rate: share("developmentFeeRate"),
            permitting_cost_reduction: share("permittingCostReduction"),
            redevelopment_affordable_floor: share("redevelopmentAffordableFloor"),
            lower_income_relocation_protection: share("lowerIncomeRelocationProtection"),
        };
        if self.city.change_policy(policy).is_err() {
            page::write(POLICY_STATUS, "Policy update failed.");
            return;
        }
        self.edited();
        let policy = self.city.policy().state();
        let percent = |share: f64| plain(round(share * 100.0));
        let text = format!(
            "Policy applied: {}% affordable share · {}% redevelopment floor · {}% lower-income relocation protection.",
            percent(policy.affordable_housing_share),
            percent(policy.redevelopment_affordable_floor),
            percent(policy.lower_income_relocation_protection)
        );
        self.show_policy();
        self.show_housing();
        page::write(POLICY_STATUS, &text);
        page::focus(r#"[data-action="apply-development-policy"]"#);
    }
}
