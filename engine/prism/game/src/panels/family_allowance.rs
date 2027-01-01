//! Money for families: whom it helps, and what it costs.

use prism_city::city::City;
use prism_city::family_allowance::{ALLOWANCES, Allowance, CITY_SHARE, Families, Promise, each};

use super::rows::{Row, integer, money, percent, rows_html};
use crate::numbers::fixed;

pub fn status(city: &City) -> String {
    let promise = city.family_allowance().promise();
    let (chosen, families) = (promise.allowance, promise.families);
    let children = integer(city.children(families));
    if chosen == Allowance::None {
        let children = integer(city.children(Families::All));
        return format!("Families get nothing for their children. {children} children live here.");
    }
    if city.paid_allowance().allowance == Allowance::None {
        return "Families get nothing now, as the city did not pay all its bills of last month. It goes on when the city pays them.".to_owned();
    }
    let who = match families {
        Families::All => "Families",
        Families::Poor => "Families with low incomes",
    };
    format!(
        "{who} get {} a month for each of {children} children. The city pays {} of it, which is {}, and the country pays the rest.",
        money(each(chosen)),
        money(city.allowance_cost(promise)),
        percent(CITY_SHARE)
    )
}

/// What each other choice would change today. Empty as long as no children live here.
pub fn html(city: &City) -> String {
    if city.children(Families::All) <= 0.0 {
        return String::new();
    }
    let poor = |promise| {
        let incomes = city.incomes_with(city.minimum_wage(), promise);
        let wealth = city.wealth_if(false, city.rent_help(), incomes);
        wealth.all.poor
    };
    let chosen = city.family_allowance().promise();
    let now = fixed(poor(city.paid_allowance()), 1);
    let promises = ALLOWANCES.into_iter().flat_map(|allowance| {
        let all = match allowance {
            Allowance::None => &[Families::All][..],
            _ => &[Families::All, Families::Poor],
        };
        all.iter().map(move |&families| Promise {
            allowance,
            families,
        })
    });
    let others = promises.filter(|it| match chosen.allowance {
        Allowance::None => it.allowance != Allowance::None,
        _ => *it != chosen,
    });
    let rows = others.map(|promise| {
        let amount = money(each(promise.allowance));
        let label = match (promise.allowance, promise.families) {
            (Allowance::None, _) => "Without".to_owned(),
            (_, Families::All) => format!("With {amount} for all"),
            (_, Families::Poor) => format!("With {amount} for low incomes"),
        };
        Row::new(
            label,
            format!(
                "{} poor households, now {now} · the city pays {} a month",
                fixed(poor(promise), 1),
                money(city.allowance_cost(promise))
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
        city.support_families(Allowance::Small);
        let text = status(&city);
        assert!(
            text.contains("Families get $60 a month for each of "),
            "{text}"
        );
        assert!(html(&city).contains("Without") && !html(&city).contains("With $60 for all"));
        assert!(html(&city).contains("With $60 for low incomes"));
        city.support_only(Families::Poor);
        assert!(status(&city).starts_with("Families with low incomes get $60"));
        assert!(html(&city).contains("With $60 for all"));
        assert!(!html(&city).contains("With $60 for low incomes"));
    }
}
