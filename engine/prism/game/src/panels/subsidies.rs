//! What the city pays to firms, and which of them need it.

use prism_city::city::City;
use prism_city::subsidies::Support;
use prism_domain::subsidies::Trade;

use crate::numbers::{dollars, whole};

/// Books are settled every so many ticks.
const SETTLEMENT_TICKS: u64 = 250;
/// What the text takes as an example if there are no subsidies.
const EXAMPLE: f64 = 0.2;

/// The names of the choices, in the order in which players read them.
pub const TRADES: [(Trade, &str); 4] = [
    (Trade::All, "all"),
    (Trade::Shops, "shops"),
    (Trade::Warehouses, "warehouses"),
    (Trade::Factories, "factories"),
];

pub fn choice(trade: Trade) -> &'static str {
    TRADES
        .iter()
        .find(|it| it.0 == trade)
        .map_or("all", |it| it.1)
}

pub fn of_choice(name: &str) -> Option<Trade> {
    TRADES.iter().find(|it| it.1 == name).map(|it| it.0)
}

/// Those who get money, in a sentence.
pub fn who(trade: Trade) -> &'static str {
    match trade {
        Trade::All => "all firms",
        Trade::Shops => "shops",
        Trade::Warehouses => "wholesale and warehouses",
        Trade::Factories => "factories",
    }
}

fn percent(share: f64) -> String {
    whole(share * 100.0) + "%"
}

fn count(firms: usize) -> String {
    if firms == 1 {
        "1 firm".to_owned()
    } else {
        format!("{firms} firms")
    }
}

pub fn status(city: &City) -> String {
    let support = city.subsidies().support();
    let is_paid = support.share() > 0.0;
    let example = Support::new(EXAMPLE, support.trade()).unwrap_or_default();
    let outlook = city.forecast_subsidies(if is_paid { support } else { example });
    let ticks = SETTLEMENT_TICKS - city.tick % SETTLEMENT_TICKS;
    let paid = city.economy().ledger().flows.subsidy as f64 / 100.0;
    let (firms, amount) = (count(outlook.firms), dollars(outlook.amount, 2));
    let mut text = match (is_paid, outlook.firms) {
        (true, 0) => "No such firm has settled its books yet.".to_owned(),
        (true, _) => {
            format!("If the next books are like the last, {firms} get {amount} in {ticks} ticks.")
        }
        (false, 0) => "The city pays nothing to firms.".to_owned(),
        (false, _) => format!(
            "The city pays nothing to firms. {} of the wages would be {amount} for {firms}.",
            percent(EXAMPLE)
        ),
    };
    if outlook.firms > 0 {
        let would = if is_paid { "" } else { "would " };
        text += &format!(
            " {} {would}need it to make no loss.",
            match outlook.rescued {
                0 => "None of them".to_owned(),
                rescued => format!("{rescued} of them"),
            }
        );
    }
    if paid > 0.0 {
        text += &format!(" Paid so far: {}.", dollars(paid, 2));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_see_who_gets_money_and_who_needs_it() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(status(&city), "The city pays nothing to firms.");
        while city.tick < 740 {
            city.step().ok().unwrap();
        }
        let none = status(&city);
        assert!(none.contains("20% of the wages would be $"), "{none}");
        city.support_firms(Support::new(0.3, Trade::All).unwrap());
        let text = status(&city);
        assert!(text.contains(" in 10 ticks."), "{text}");
        assert!(text.contains("to make no loss."), "{text}");
        while city.tick < 760 {
            city.step().ok().unwrap();
        }
        assert!(status(&city).contains(" Paid so far: $"));
    }

    #[test]
    fn choices_have_names() {
        for (trade, name) in TRADES {
            assert_eq!(choice(trade), name);
            assert_eq!(of_choice(name), Some(trade));
        }
        assert_eq!(of_choice("banks"), None);
    }
}
