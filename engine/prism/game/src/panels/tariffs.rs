//! What homes and firms pay for water and sewage, with each choice.

use prism_city::city::City;
use prism_city::tariffs::{Bills, SHARES};

use crate::numbers::dollars;

fn name(share: f64) -> &'static str {
    if share < 1.0 {
        "half the price of homes"
    } else if share > 1.0 {
        "twice the price of homes"
    } else {
        "the same price as homes"
    }
}

/// What the player reads after a choice.
pub fn chosen(share: f64, what: &str) -> String {
    format!("Firms now pay {} for {what}.", name(share))
}

fn status(price: f64, share: f64, bills: Bills) -> String {
    if price == 0.0 {
        return "Nobody pays yet, so this makes no difference.".to_owned();
    }
    let money = |value| dollars(value, 2);
    let others = SHARES.into_iter().filter(|it| *it != share);
    let others = others.map(|it| format!("{} at {}", money(bills.firms * it), name(it)));
    let others: Vec<String> = others.collect();
    format!(
        "Homes pay {} each month and firms {}. Firms would pay {}.",
        money(bills.homes),
        money(bills.firms * share),
        others.join(", or ")
    )
}

pub fn of_water(city: &City) -> String {
    let charges = city.water_charges();
    let share = charges.firm_share().value();
    status(charges.price(), share, city.water_bills())
}

pub fn of_sewage(city: &City) -> String {
    let charges = city.sewage_charges();
    let share = charges.firm_share().value();
    status(charges.price(), share, city.sewage_bills())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_see_what_each_choice_brings() {
        let bills = Bills {
            homes: 30.0,
            firms: 10.0,
        };
        assert_eq!(
            status(0.25, 2.0, bills),
            "Homes pay $30.00 each month and firms $20.00. Firms would pay $5.00 at half the \
             price of homes, or $10.00 at the same price as homes."
        );
        let mut city = City::living().ok().unwrap();
        assert!(of_water(&city).starts_with("Nobody pays yet"));
        city.set_water_price(0.25).unwrap();
        city.set_sewage_price(0.25).unwrap();
        for _ in 0..60 {
            city.step().unwrap();
        }
        assert!(of_water(&city).contains(" at half the price of homes, or "));
        assert!(of_sewage(&city).contains(" at twice the price of homes."));
        assert_eq!(
            chosen(0.5, "water"),
            "Firms now pay half the price of homes for water."
        );
    }
}
