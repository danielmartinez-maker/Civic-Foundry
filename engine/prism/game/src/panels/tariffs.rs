//! What homes and firms pay for water and sewage, and what households with low incomes do,
//! with each choice.

use prism_city::city::City;
use prism_city::tariffs::{Bills, SHARES, SocialTariff};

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

const NOBODY_PAYS: &str = "Nobody pays yet, so this makes no difference.";

fn status(is_free: bool, share: f64, tariff: SocialTariff, bills: Bills) -> String {
    if is_free {
        return NOBODY_PAYS.to_owned();
    }
    let money = |value| dollars(value, 2);
    let others = SHARES.into_iter().filter(|it| *it != share);
    let others = others.map(|it| format!("{} at {}", money(bills.firms * it), name(it)));
    let others: Vec<String> = others.collect();
    format!(
        "Homes pay {} each month and firms {}. Firms would pay {}.",
        money(bills.of_homes(tariff)),
        money(bills.firms * share),
        others.join(", or ")
    )
}

pub fn of_water(city: &City) -> String {
    let charges = city.water_charges();
    let share = charges.firm_share().value();
    status(
        charges.is_free(),
        share,
        city.social_tariff(),
        city.water_bills(),
    )
}

pub fn of_sewage(city: &City) -> String {
    let charges = city.sewage_charges();
    let share = charges.firm_share().value();
    status(
        charges.price() == 0.0,
        share,
        city.social_tariff(),
        city.sewage_bills(),
    )
}

/// What households with low incomes pay for water and sewage together, and what the city
/// gives up for that.
pub fn of_low_incomes(city: &City) -> String {
    if city.water_charges().is_free() && city.sewage_charges().price() == 0.0 {
        return NOBODY_PAYS.to_owned();
    }
    let (water, sewage) = (city.water_bills(), city.sewage_bills());
    low_incomes(city.social_tariff(), water.low_incomes + sewage.low_incomes)
}

fn low_incomes(tariff: SocialTariff, full: f64) -> String {
    let pay = |tariff: SocialTariff| dollars(full * tariff.share(), 2);
    let spared = dollars(full * (1.0 - tariff.share()), 2);
    match tariff {
        SocialTariff::Full => format!(
            "Households with low incomes pay {} each month for water and sewage. The city would get {} less at half the price, or all of it less if they pay nothing.",
            pay(tariff),
            pay(SocialTariff::Half)
        ),
        SocialTariff::Half | SocialTariff::Free => format!(
            "Households with low incomes pay {} each month for water and sewage instead of {}. The city gets {spared} less.",
            pay(tariff),
            pay(SocialTariff::Full)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_see_what_each_choice_brings() {
        let bills = Bills {
            homes: 30.0,
            low_incomes: 12.0,
            firms: 10.0,
        };
        assert_eq!(
            status(false, 2.0, SocialTariff::Full, bills),
            "Homes pay $30.00 each month and firms $20.00. Firms would pay $5.00 at half the \
             price of homes, or $10.00 at the same price as homes."
        );
        let text = status(false, 1.0, SocialTariff::Half, bills);
        assert!(text.starts_with("Homes pay $24.00 each month and firms $10.00."));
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

    #[test]
    fn players_see_what_help_for_low_incomes_costs() {
        assert_eq!(
            low_incomes(SocialTariff::Full, 12.0),
            "Households with low incomes pay $12.00 each month for water and sewage. The city \
             would get $6.00 less at half the price, or all of it less if they pay nothing."
        );
        assert_eq!(
            low_incomes(SocialTariff::Half, 12.0),
            "Households with low incomes pay $6.00 each month for water and sewage instead of \
             $12.00. The city gets $6.00 less."
        );
        let free = low_incomes(SocialTariff::Free, 12.0);
        assert!(free.contains("pay $0.00 each month") && free.ends_with("$12.00 less."));
        let mut city = City::living().ok().unwrap();
        assert_eq!(of_low_incomes(&city), NOBODY_PAYS);
        // One of the two is enough.
        city.set_sewage_price(0.25).unwrap();
        assert!(of_low_incomes(&city).contains("would get $"));
    }
}
