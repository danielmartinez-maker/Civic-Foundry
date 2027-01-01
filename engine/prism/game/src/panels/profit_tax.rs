//! What a tax on the profits of firms brings, and who pays it.

use prism_city::city::City;
use prism_city::economy::Economy;
use prism_city::profit_tax::{ProfitRate, SPARED_SETTLEMENTS};

use crate::numbers::{dollars, whole};

/// Books are settled every so many ticks.
const SETTLEMENT_TICKS: u64 = 250;
/// What the text takes as an example if there is no tax.
const EXAMPLE: f64 = 0.1;

fn percent(share: f64) -> String {
    whole(share * 100.0) + "%"
}

/// How long new firms can be spared, in months.
fn spared_months() -> u64 {
    SPARED_SETTLEMENTS * SETTLEMENT_TICKS / 50
}

pub fn status(city: &City) -> String {
    let rate = city.profit_tax().rate();
    let has_tax = rate.share() > 0.0;
    let example = ProfitRate::new(EXAMPLE, rate.spares_new()).unwrap_or_default();
    let example = example.with_losses(rate.offsets_losses());
    let forecast = city.forecast_profit_tax(if has_tax { rate } else { example });
    let ticks = Economy::ticks_to_settlement(city.tick);
    let paid = city.economy().ledger().flows.profit_tax as f64 / 100.0;
    let mut text = if forecast.firms == 0 {
        "No firm has settled its books yet.".to_owned()
    } else if has_tax {
        format!(
            "If the next books are like the last, {} of {} firms pay {} in {ticks} ticks.",
            forecast.payers,
            forecast.firms,
            dollars(forecast.amount, 2)
        )
    } else {
        format!(
            "Firms pay no tax on profits. At {}, {} of {} firms would pay {} for their last books.",
            percent(EXAMPLE),
            forecast.payers,
            forecast.firms,
            dollars(forecast.amount, 2)
        )
    };
    if paid > 0.0 {
        text += &format!(" Paid so far: {}.", dollars(paid, 2));
    }
    if has_tax {
        text += " Firms that pay are weaker and grow less, and fewer people start one.";
    }
    if has_tax && rate.spares_new() {
        text += &format!(" New firms pay nothing for {} months.", spared_months());
    }
    if has_tax && rate.offsets_losses() {
        text += &if forecast.losses > 0.0 {
            format!(
                " After that, losses of {} could still lower later tax.",
                dollars(forecast.losses, 2)
            )
        } else {
            " Losses lower the tax on later profits.".to_owned()
        };
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_see_which_losses_are_left() {
        let mut city = City::living().ok().unwrap();
        city.set_profit_tax(ProfitRate::new(0.2, false).unwrap().with_losses(true));
        assert!(!status(&city).contains("losses of"));
        for _ in 0..1_100 {
            city.step().unwrap();
        }
        let text = status(&city);
        assert!(text.contains(" After that, losses of $"), "{text}");
    }

    #[test]
    fn players_see_who_pays_and_how_much() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(status(&city), "No firm has settled its books yet.");
        while city.tick < 982 {
            city.step().unwrap();
        }
        let free = status(&city);
        assert!(
            free.starts_with("Firms pay no tax on profits. At 10%, "),
            "{free}"
        );
        assert!(!free.contains("Paid so far"));

        city.set_profit_tax(ProfitRate::new(0.2, false).unwrap());
        let taxed = status(&city);
        assert!(taxed.contains(" in 10 ticks."), "{taxed}");
        assert!(taxed.contains("fewer people start one"));
        assert!(!taxed.contains("New firms"));
        city.set_profit_tax(ProfitRate::new(0.2, true).unwrap());
        assert!(status(&city).ends_with("New firms pay nothing for 10 months."));

        city.set_profit_tax(ProfitRate::new(0.2, false).unwrap());
        while city.economy().ledger().flows.profit_tax == 0 && city.tick < 6_000 {
            city.step().unwrap();
        }
        assert!(status(&city).contains(" Paid so far: $"));
    }
}
