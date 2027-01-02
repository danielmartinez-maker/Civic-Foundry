//! Authoring one personal city challenge through existing Goals and named edits.
use prism_city::goals::{ChallengeMetric, CharterStatus, challenge_reviews};

use crate::{app::App, page};

const START: &str = r#"[data-action="start-custom-challenge"]"#;
const CLEAR: &str = r#"[data-action="clear-custom-challenge"]"#;
const METRIC: &str = "#custom-challenge-metric";
const TARGET: &str = "#custom-challenge-target";
const MONTHS: &str = "#custom-challenge-months";

impl App {
    pub fn show_custom_challenge(&self) {
        let challenge = self.city.goals().custom_challenge();
        page::set_disabled(START, challenge.is_some());
        page::set_disabled(CLEAR, challenge.is_none());
        for field in [METRIC, TARGET, MONTHS] {
            page::set_disabled(field, challenge.is_some());
        }
        if let Some(challenge) = challenge {
            let id = match challenge.metric {
                ChallengeMetric::Residents => "residents",
                ChallengeMetric::RecurringBalance => "recurring-balance",
            };
            page::set_value(METRIC, id);
            page::set_value(TARGET, &challenge.target.to_string());
            page::set_value(MONTHS, &challenge.months.to_string());
        }
        self.refresh_custom_challenge_status();
    }

    /// Refresh only the live result and measure, without touching authoring controls.
    pub fn refresh_custom_challenge_status(&self) {
        let status = if let Some(challenge) = self.city.goals().custom_challenge() {
            let label = match challenge.metric {
                ChallengeMetric::Residents => "residents",
                ChallengeMetric::RecurringBalance => "dollars of monthly recurring balance",
            };
            let current = self.city.custom_challenge_value().unwrap_or_default();
            let (first, last) = challenge_reviews(&challenge).unwrap_or_default();
            let verdict = match self.city.custom_challenge_status() {
                Some(CharterStatus::Open) => "Open".into(),
                Some(CharterStatus::Won(at)) => format!("Won at tick {at}"),
                Some(CharterStatus::Missed) => "Missed".into(),
                None => "Unavailable".into(),
            };
            format!(
                "{verdict}. Target: {} {label}. Current measure: {current:.2}. First review tick {first}; final review tick {last}.",
                challenge.target
            )
        } else {
            "No custom challenge.".into()
        };
        page::write("[data-custom-challenge-status]", &status);
    }

    pub fn start_custom_challenge(&mut self) {
        let metric = match page::value(METRIC).as_str() {
            "residents" => ChallengeMetric::Residents,
            "recurring-balance" => ChallengeMetric::RecurringBalance,
            _ => {
                self.tell(Err("Choose a challenge measure.".to_owned()));
                return;
            }
        };
        let (Ok(target), Ok(months)) = (page::value(TARGET).parse(), page::value(MONTHS).parse())
        else {
            self.tell(Err(
                "Choose a whole-number target and monthly deadline.".to_owned()
            ));
            return;
        };
        let result = self.city.start_custom_challenge(metric, target, months);
        let changed = result.is_ok();
        self.tell(
            result
                .map(|()| "Custom challenge started.".to_owned())
                .map_err(|why| why.message().to_owned()),
        );
        if changed {
            self.edited();
            self.show_custom_challenge();
            page::focus(CLEAR);
        }
    }

    pub fn clear_custom_challenge(&mut self) {
        let result = self.city.clear_custom_challenge();
        let changed = result.is_ok();
        self.tell(
            result
                .map(|()| "Custom challenge cleared.".to_owned())
                .map_err(|why| why.message().to_owned()),
        );
        if changed {
            self.edited();
            self.show_custom_challenge();
            page::focus(START);
        }
    }
}
