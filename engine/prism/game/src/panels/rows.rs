//! Rows of the housing panels, and how they write numbers and names.

use prism_domain::households::{Band, HouseholdKind};
use prism_domain::js_math::round;
use prism_domain::property::{OwnerKind, SavedDisplacements, SavedOwner};
use prism_world::js_math::clamp01;

use super::escape;
use crate::numbers::{fixed, grouped, whole};

const UNKNOWN: &str = "—";

pub struct Row {
    label: String,
    value: String,
}

impl Row {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }

    pub fn html(&self) -> String {
        format!(
            r#"<div class="economy-row"><span>{}</span><strong>{}</strong></div>"#,
            escape(&self.label),
            escape(&self.value)
        )
    }
}

pub fn rows_html<'a>(rows: impl IntoIterator<Item = &'a Row>) -> String {
    let rows: String = rows.into_iter().map(Row::html).collect();
    format!(r#"<div class="economy-grid">{rows}</div>"#)
}

/// Uses `write` for numbers and a dash for anything else.
fn known(value: f64, write: impl Fn(f64) -> String) -> String {
    if value.is_finite() {
        write(value)
    } else {
        UNKNOWN.to_owned()
    }
}

/// A share from 0 to 1.
pub fn percent(share: f64) -> String {
    known(share, |share| whole(clamp01(share) * 100.0) + "%")
}

/// A share that can be more than everything or less than nothing.
pub fn open_percent(share: f64) -> String {
    known(share, |share| whole(share * 100.0) + "%")
}

pub fn fine_percent(share: f64) -> String {
    known(share, |share| fixed(share * 100.0, 2) + "%")
}

pub fn index(value: f64) -> String {
    known(value, |value| fixed(value, 2))
}

pub fn number(value: f64) -> String {
    known(value, |value| fixed(value, usize::from(value < 100.0)))
}

pub fn integer(value: f64) -> String {
    known(value, whole)
}

pub fn money(value: f64) -> String {
    known(value, |value| format!("${}", grouped(round(value), 0, 0)))
}

/// Puts a dot between parts. `none` is for when there are none.
pub fn joined(parts: impl Iterator<Item = String>, none: &str) -> String {
    let parts: Vec<_> = parts.collect();
    if parts.is_empty() {
        none.to_owned()
    } else {
        parts.join(" · ")
    }
}

/// Starts with a capital letter. All names here are ASCII.
pub fn capitalized(name: &str) -> String {
    let mut name = name.to_owned();
    if let Some(first) = name.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    name
}

pub fn band_name(band: Band) -> &'static str {
    match band {
        Band::Lower => "lower",
        Band::Middle => "middle",
        Band::Upper => "upper",
    }
}

pub fn household_name(kind: HouseholdKind) -> &'static str {
    match kind {
        HouseholdKind::YoungSingle => "young singles",
        HouseholdKind::Single => "singles",
        HouseholdKind::Couple => "couples",
        HouseholdKind::Family => "families",
        HouseholdKind::SingleParent => "single parents",
        HouseholdKind::SeniorSingle => "single seniors",
        HouseholdKind::SeniorCouple => "senior couples",
    }
}

pub fn owner_name(kind: OwnerKind) -> &'static str {
    match kind {
        OwnerKind::Household => "household",
        OwnerKind::Landlord => "landlord",
        OwnerKind::Developer => "developer",
        OwnerKind::Firm => "firm",
        OwnerKind::Institutional => "institutional investor",
        OwnerKind::Government => "government",
    }
}

/// How many owners of each kind there are.
pub fn count_kinds(owners: &[SavedOwner]) -> [(OwnerKind, usize); 6] {
    [
        OwnerKind::Household,
        OwnerKind::Landlord,
        OwnerKind::Developer,
        OwnerKind::Firm,
        OwnerKind::Institutional,
        OwnerKind::Government,
    ]
    .map(|kind| (kind, owners.iter().filter(|it| it.kind == kind).count()))
}

/// How many requests for a permit are at each stage, after a dot each.
pub fn planning_stages(counts: [i64; 6]) -> String {
    const NAMES: [&str; 6] = [
        "concept",
        "zoning check",
        "variance hearing",
        "planning review",
        "permit",
        "awaiting financing",
    ];
    let stages = counts.iter().zip(NAMES).filter(|&(&count, _)| count > 0);
    stages
        .map(|(count, name)| format!(" · {count} {name}"))
        .collect()
}

/// How often something kept homes from making way for others.
pub fn blocked(displaced: &SavedDisplacements, reason: &str) -> i64 {
    displaced.blocked.get(reason).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_match_the_game() {
        assert_eq!(money(1_234_567.5), "$1,234,568");
        assert_eq!(money(-5.2), "$-5");
        assert_eq!(money(f64::NAN), "—");
        assert_eq!(number(99.96), "100.0");
        assert_eq!(number(100.4), "100");
        assert_eq!(percent(1.7), "100%");
        assert_eq!(open_percent(1.7), "170%");
        assert_eq!(fine_percent(0.061_25), "6.13%");
    }

    #[test]
    fn stages_without_requests_do_not_show() {
        assert_eq!(planning_stages([0; 6]), "");
        assert_eq!(
            planning_stages([2, 0, 0, 0, 0, 1]),
            " · 2 concept · 1 awaiting financing"
        );
    }
}
