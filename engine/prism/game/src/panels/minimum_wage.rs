//! What firms have to pay at least: whom it helps, and what it costs firms.

use prism_city::city::City;
use prism_city::city::minimum_wage::Payers;
use prism_city::homes::{Band, Incomes, MinimumWage};

use super::rows::{Row, money, percent, rows_html};
use crate::numbers::fixed;

/// The choices on the page.
const CHOICES: [(&str, Option<MinimumWage>); 4] = [
    ("none", None),
    ("ten", Some(MinimumWage::TenPercent)),
    ("twenty", Some(MinimumWage::TwentyPercent)),
    ("thirty", Some(MinimumWage::ThirtyPercent)),
];

pub fn of_choice(choice: &str) -> Option<Option<MinimumWage>> {
    CHOICES.iter().find(|it| it.0 == choice).map(|it| it.1)
}

pub fn choice(city: &City) -> &'static str {
    let wage = city.minimum_wage();
    CHOICES
        .iter()
        .find(|it| it.1 == wage)
        .map_or("none", |it| it.0)
}

/// What people with low incomes earn with it.
fn income(wage: Option<MinimumWage>) -> String {
    money(Incomes::with(wage).of(Band::Lower))
}

pub fn status(city: &City) -> String {
    match city.minimum_wage() {
        None => format!(
            "Firms can pay what they want. People with low incomes earn {} a month with full work.",
            income(None)
        ),
        wage => format!(
            "People with low incomes earn at least {} a month with full work, and not {}.",
            income(wage),
            income(None)
        ),
    }
}

/// What a choice would mean for firms.
fn for_firms(payers: Payers) -> String {
    if payers.firms == 0 {
        return "no firm has closed its books yet".to_owned();
    }
    let change = if payers.rise < 0.0 { "less" } else { "more" };
    format!(
        "firms pay {} {change} in wages · {} of {} firms would start to lose money",
        percent(payers.rise.abs()),
        payers.in_danger,
        payers.firms
    )
}

/// What each choice would change today. Empty as long as nobody lives here.
pub fn html(city: &City) -> String {
    let poor = |wage| {
        let incomes = city.incomes_with(wage, city.paid_allowance());
        city.wealth_if(city.employment_rate(), city.rent_help(), incomes)
            .all
    };
    let now = poor(city.minimum_wage());
    if now.households <= 0.0 {
        return String::new();
    }
    let others = CHOICES.iter().filter(|it| it.1 != city.minimum_wage());
    let rows = others.map(|&(_, wage)| {
        let label = match wage {
            None => "Without".to_owned(),
            Some(_) => {
                let raise = Incomes::with(wage).factor(Band::Lower) - 1.0;
                format!("With {} more", percent(raise))
            }
        };
        Row::new(
            label,
            format!(
                "{} poor households, now {} · {}",
                fixed(poor(wage).poor, 1),
                fixed(now.poor, 1),
                for_firms(city.wage_payers(wage))
            ),
        )
    });
    let rows: Vec<_> = rows.collect();
    format!(
        r#"<p class="legend">If the city chose it today, and nobody moved or lost work:</p>{}"#,
        rows_html(&rows)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_each_choice_does() {
        let mut city = City::living().ok().unwrap();
        assert!(html(&city).contains("no firm has closed its books yet"));
        while !html(&city).contains("firms pay") {
            city.step().ok().unwrap();
            assert!(city.tick < 5_000, "firms never settle");
        }
        assert!(status(&city).contains("earn $1,500 a month"));
        let text = html(&city);
        for raise in ["With 10% more", "With 20% more", "With 30% more"] {
            assert!(text.contains(raise), "{text}");
        }
        city.set_minimum_wage(Some(MinimumWage::TwentyPercent));
        assert!(status(&city).contains("at least $1,800 a month"));
        assert_eq!(choice(&city), "twenty");
        let text = html(&city);
        assert!(text.contains("Without") && text.contains("less in wages"));
    }

    #[test]
    fn every_choice_has_a_name() {
        for (name, wage) in CHOICES {
            assert_eq!(of_choice(name), Some(wage));
        }
        assert_eq!(of_choice("double"), None);
    }
}
