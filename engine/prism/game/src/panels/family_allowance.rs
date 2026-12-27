//! Money for families: whom it helps, and what it costs.

use prism_city::city::City;
use prism_city::family_allowance::{ALLOWANCES, Allowance, CITY_SHARE, each};

use super::rows::{Row, money, number, percent, rows_html};
use crate::numbers::fixed;

/// The choices on the page.
const CHOICES: [(&str, Allowance); 3] = [
    ("none", Allowance::None),
    ("small", Allowance::Small),
    ("large", Allowance::Large),
];

pub fn of_choice(choice: &str) -> Option<Allowance> {
    CHOICES.iter().find(|it| it.0 == choice).map(|it| it.1)
}

pub fn choice(city: &City) -> &'static str {
    let allowance = city.family_allowance().allowance();
    let found = CHOICES.iter().find(|it| it.1 == allowance);
    found.map_or("none", |it| it.0)
}

pub fn status(city: &City) -> String {
    let children = number(city.children());
    let chosen = city.family_allowance().allowance();
    if chosen == Allowance::None {
        return format!("Families get nothing for their children. {children} children live here.");
    }
    if city.paid_allowance() == Allowance::None {
        return "Families get nothing now, as the city did not pay all its bills of last month. It goes on when the city pays them.".to_owned();
    }
    format!(
        "Families get {} a month for each of {children} children. The city pays {} of it, which is {}, and the country pays the rest.",
        money(each(chosen)),
        money(city.allowance_cost(chosen)),
        percent(CITY_SHARE)
    )
}

/// What each other choice would change today. Empty as long as no children live here.
pub fn html(city: &City) -> String {
    if city.children() <= 0.0 {
        return String::new();
    }
    let poor = |allowance| {
        let incomes = city.incomes_with(city.minimum_wage(), allowance);
        let wealth = city.wealth_if(city.employment_rate(), city.rent_help(), incomes);
        wealth.all.poor
    };
    let chosen = city.family_allowance().allowance();
    let now = fixed(poor(city.paid_allowance()), 1);
    let others = ALLOWANCES.into_iter().filter(|it| *it != chosen);
    let rows = others.map(|allowance| {
        let label = match allowance {
            Allowance::None => "Without".to_owned(),
            _ => format!("With {}", money(each(allowance))),
        };
        Row::new(
            label,
            format!(
                "{} poor households, now {now} · the city pays {} a month",
                fixed(poor(allowance), 1),
                money(city.allowance_cost(allowance))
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
    fn players_read_whom_each_choice_helps_and_what_it_costs() {
        let empty = City::starter().ok().unwrap();
        assert_eq!(html(&empty), "");
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("Families get nothing for their children."));
        assert!(html(&city).contains("With $120"));
        assert_eq!(of_choice("much"), None);
        let small = of_choice("small").unwrap();
        city.support_families(small);
        assert_eq!(choice(&city), "small");
        let text = status(&city);
        assert!(
            text.contains("Families get $60 a month for each of "),
            "{text}"
        );
        assert!(html(&city).contains("Without") && !html(&city).contains("With $60"));
    }
}
