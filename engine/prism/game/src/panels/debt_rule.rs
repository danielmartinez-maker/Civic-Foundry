//! The rule on debt.

use prism_city::city::City;
use prism_city::debt_rule::{DISCOUNT, DOUBT, OwesTooMuch};

use super::budget::plural;
use super::rows::money;

fn points(share: f64) -> String {
    let points = share * 100.0;
    format!(
        "{points} {}",
        if points == 1.0 { "point" } else { "points" }
    )
}

pub fn status(city: &City) -> String {
    let rule = city.debt_rule();
    let most = money(city.debt_under_rule());
    let mut text = if rule.is_kept() {
        format!("The city promises to owe {most} at most.")
    } else {
        format!(
            "With a rule, the city could owe {most} at most, and bonds would cost {} less each year.",
            points(DISCOUNT)
        )
    };
    if rule.doubt() > 0 {
        text += &format!(
            " Lenders do not forget for {} that the city gave up its rule. Until then, bonds cost {} more.",
            plural(rule.doubt() as usize, "month", "months"),
            points(DOUBT)
        );
    } else if rule.is_kept() {
        text += &format!(" New bonds cost {} less each year.", points(DISCOUNT));
    }
    text
}

pub fn refusal(city: &City, _: OwesTooMuch) -> String {
    format!(
        "The city owes {} already. Pay back bonds first: with the rule it could owe {} at most.",
        money(city.bonds().owed()),
        money(city.debt_under_rule())
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_a_rule_is_worth() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).contains("bonds would cost 0.5 points less"));
        city.keep_debt_rule(true).ok().unwrap();
        assert!(status(&city).contains("New bonds cost 0.5 points less"));
        city.keep_debt_rule(false).ok().unwrap();
        assert!(status(&city).contains("for 12 months"), "{}", status(&city));
        assert!(status(&city).contains("bonds cost 1 point more"));
    }
}
