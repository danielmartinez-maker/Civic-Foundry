//! How the households of a city changed from month to month.

use prism_city::city::City;
use prism_city::household_months::{Month, month_number};

use super::rows::{Row, household_name, integer, money, rows_html};

const SHOWN_MONTHS: usize = 6;
/// Comparisons go back so many months at most.
const YEAR: usize = 12;

fn dollars(cents: i64) -> String {
    money(cents as f64 / 100.0)
}

/// With a sign, unless nothing changed.
fn change(now: i64, before: i64, write: impl Fn(i64) -> String) -> String {
    let more = now - before;
    match more {
        0 => "no change".to_owned(),
        1.. => format!("+{}", write(more)),
        _ => format!("−{}", write(-more)),
    }
}

/// How much is different from `before`.
fn since(before: &Month, now: &Month) -> Row {
    let count = |it: i64| integer(it as f64);
    let counts = |now: u32, before: u32| change(now.into(), before.into(), count);
    Row::new(
        format!("Since month {}", month_number(before.tick)),
        format!(
            "People: {} · with work: {} · looking for work: {} · income: {} · savings: {} · debt: {}",
            counts(now.people, before.people),
            counts(now.employed, before.employed),
            counts(now.unemployed, before.unemployed),
            change(now.income, before.income, dollars),
            change(now.savings, before.savings, dollars),
            change(now.debt, before.debt, dollars),
        ),
    )
}

fn row(it: &Month) -> Row {
    Row::new(
        format!("Month {}", month_number(it.tick)),
        format!(
            "{} people in {} households · {} work, {} look for work · {} came in, {} went out · {} saved, {} owed",
            integer(it.people.into()),
            integer(it.households.into()),
            integer(it.employed.into()),
            integer(it.unemployed.into()),
            dollars(it.income),
            dollars(it.spending),
            dollars(it.savings),
            dollars(it.debt),
        ),
    )
}

fn kind_history(months: &[Month]) -> String {
    let observations = months
        .iter()
        .rev()
        .filter_map(|month| month.by_kind.as_ref().map(|parts| (month, parts)))
        .take(SHOWN_MONTHS);
    let mut content = String::new();
    for (month, parts) in observations {
        let rows: Vec<_> = parts.iter().map(|part| Row::new(
            household_name(part.kind),
            format!(
                "{} people in {} households · {} work, {} look for work · {} saved, {} owed",
                integer(part.people.into()), integer(part.households.into()),
                integer(part.employed.into()), integer(part.unemployed.into()),
                dollars(part.savings), dollars(part.debt),
            )
        )).collect();
        content.push_str(&format!(
            "<details><summary>Observed household types in month {}</summary>{}</details>",
            month_number(month.tick),
            rows_html(&rows)
        ));
    }
    if content.is_empty() {
        return content;
    }
    format!(
        r#"<section data-testid="household-kind-months"><h3 class="dashboard-heading">Observed household types</h3><p class="legend">Actual counts and financial stocks at month end. Income and spending by household type are not recorded.</p>{content}</section>"#
    )
}

/// Empty before the first month ended.
pub fn html(city: &City) -> String {
    let months = city.households().months().all();
    let Some(last) = months.last() else {
        return String::new();
    };
    let first = &months[months.len().saturating_sub(YEAR + 1)];
    let mut rows = Vec::new();
    if first.tick < last.tick {
        rows.push(since(first, last));
    }
    rows.extend(months.iter().rev().take(SHOWN_MONTHS).map(row));
    format!(
        r#"<h3 class="dashboard-heading">Last months of all households</h3>{}{}"#,
        rows_html(&rows),
        kind_history(months)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_have_a_sign() {
        let count = |it: i64| it.to_string();
        assert_eq!(change(5, 3, count), "+2");
        assert_eq!(change(3, 5, count), "−2");
        assert_eq!(change(3, 3, count), "no change");
        assert_eq!(change(0, 120_000, dollars), "−$1,200");
    }

    #[test]
    fn the_panel_has_the_newest_months_first() {
        assert_eq!(html(&City::starter().ok().unwrap()), "");
        let mut city = City::living().ok().unwrap();
        while city.tick < 1_000 {
            city.step().unwrap();
        }
        let text = html(&city);
        let at = |what: &str| text.find(what);
        assert!(at("Month 20") < at("Month 19") && at("Month 15").is_some());
        assert!(at("Month 20").is_some() && at("Month 14").is_none());
        // A year before month 20.
        assert!(at("Since month 8").is_some(), "{text}");
        let last = city.households().months().all().last().unwrap();
        let people = format!("{} people in {} households", last.people, last.households);
        assert!(text.contains(&people), "{text}");
    }
}
