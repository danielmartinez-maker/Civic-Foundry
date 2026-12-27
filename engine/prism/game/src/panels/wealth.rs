//! How incomes and savings are spread, and who is poor.

use prism_city::city::City;
use prism_city::city::wealth::{Poverty, Wealth};
use prism_city::rent_assistance::Help;
use prism_city::wealth::{needs, year_number};

use super::rows::{Row, household_name, index, money, number, percent, rows_html};

/// Years before this one that are shown.
const SHOWN_YEARS: usize = 3;
/// The kinds of households with the most poor that are shown.
const SHOWN_KINDS: usize = 2;

fn count(poverty: &Poverty) -> String {
    format!(
        "{} households ({})",
        number(poverty.poor),
        percent(poverty.share())
    )
}

pub fn html(city: &City) -> String {
    let wealth = city.wealth();
    let heading = r#"<h3 class="dashboard-heading">Incomes &amp; Poverty</h3>"#;
    if wealth.all.households <= 0.0 {
        return format!(r#"{heading}<p class="dashboard-empty">Nobody lives here yet.</p>"#);
    }
    let mut rows = vec![
        Row::new("Poor", count(&wealth.all)),
        Row::new(
            "Poor means",
            format!(
                "less than {} a month after paying for the home, and {} more for each other person",
                money(needs(1.0)),
                money(needs(2.0) - needs(1.0))
            ),
        ),
    ];
    rows.extend(most_poor(&wealth));
    rows.extend(remedies(city, &wealth));
    rows.extend([
        Row::new(
            "Income",
            format!(
                "Half of all households have {} a month or less · gap {}",
                money(wealth.median_income),
                index(wealth.income_gap)
            ),
        ),
        Row::new(
            "Savings",
            format!(
                "Half of all households have {} or less · gap {}",
                money(wealth.median_savings),
                index(wealth.savings_gap)
            ),
        ),
        Row::new(
            "Gap",
            "0.00 if all have the same, 1.00 if one has everything",
        ),
    ]);
    let years = city.wealth_years().all().iter().rev().take(SHOWN_YEARS);
    rows.extend(years.map(|it| {
        let poverty = Poverty {
            households: it.households,
            poor: it.poor,
        };
        Row::new(
            format!("End of year {}", year_number(it.tick)),
            format!(
                "Poor: {} · income gap {} · savings gap {}",
                count(&poverty),
                index(it.income_gap),
                index(it.savings_gap)
            ),
        )
    }));
    heading.to_owned() + &rows_html(&rows)
}

/// The kinds of households with the most poor.
fn most_poor(wealth: &Wealth) -> Option<Row> {
    let mut kinds: Vec<_> = wealth.by_kind.iter().collect();
    kinds.retain(|(_, it)| it.poor > 0.0);
    kinds.sort_by(|a, b| b.1.poor.total_cmp(&a.1.poor));
    let kinds = kinds.iter().take(SHOWN_KINDS).map(|(kind, it)| {
        let share = percent(it.share());
        format!("{}, of whom {share} are poor", household_name(**kind))
    });
    let kinds: Vec<_> = kinds.collect();
    (!kinds.is_empty()).then(|| Row::new("Most poor households are", kinds.join(" · ")))
}

/// How many fewer would be poor with work for everyone, or with all help with the rent.
fn remedies(city: &City, now: &Wealth) -> Option<Row> {
    let fewer = |then: Wealth| f64::max(0.0, now.all.poor - then.all.poor);
    let work = fewer(city.wealth_if(1.0, city.rent_help(), city.incomes()));
    let help = fewer(city.wealth_if(city.employment_rate(), Help::Full, city.incomes()));
    (now.all.poor > 0.0).then(|| {
        Row::new(
            "Fewer would be poor",
            format!(
                "{} with work for everyone · {} with full rent assistance",
                number(work),
                number(help)
            ),
        )
    })
}

/// What the Inspector says of a building with poor households.
pub(crate) fn at(city: &City, cell: usize) -> Option<String> {
    let here = *city.wealth().by_building.get(&cell)?;
    (here.poor > 0.0).then(|| {
        format!(
            "Poor households: {} of {}",
            number(here.poor),
            number(here.households)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlays::{Overlay, Place, View};

    #[test]
    fn an_empty_city_says_so() {
        let city = City::starter().ok().unwrap();
        assert!(html(&city).contains("Nobody lives here yet."));
    }

    #[test]
    fn players_read_who_is_poor_and_where() {
        let mut city = City::living().ok().unwrap();
        while city.wealth_years().all().is_empty() {
            city.step().unwrap();
        }
        let wealth = city.wealth();
        let text = html(&city);
        for part in [
            count(&wealth.all),
            "less than $300 a month".to_owned(),
            "and $150 more".to_owned(),
            "Most poor households are".to_owned(),
            "with work for everyone".to_owned(),
            format!("gap {}", index(wealth.savings_gap)),
            "End of year ".to_owned(),
        ] {
            assert!(text.contains(&part), "{part}: {text}");
        }

        let view = View::named(crate::overlays::Layer::Housing, "poverty").unwrap();
        let overlay = Overlay::of(&city, view);
        assert_eq!(overlay.marks.len(), wealth.by_building.len());
        let (&cell, here) = wealth
            .by_building
            .iter()
            .find(|it| it.1.poor > 0.0)
            .unwrap();
        let mark = overlay
            .marks
            .iter()
            .find(|it| it.place == Place::Cell(cell));
        assert!((mark.unwrap().value - here.share()).abs() < 1e-9);
        let lines = crate::inspect::cell(&city, cell).lines;
        assert!(lines.contains(&at(&city, cell).unwrap()));
    }
}
