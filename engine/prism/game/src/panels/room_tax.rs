//! The tax that guests of hotels pay.

use prism_city::city::City;
use prism_city::hotels::{TAXES, USUAL_TAX, willingness};

use super::rows::{money, percent};

/// What the tax brings in, and whom it keeps away.
pub fn status(city: &City) -> String {
    let tax = city.hotels().room_tax();
    let now = city.forecast_room_tax(tax);
    let mut text = match tax {
        0 => "Guests pay no tax.".to_owned(),
        _ => format!("Each guest pays {} a week.", money(f64::from(tax))),
    };
    let willing = willingness(tax);
    if willing < 1.0 {
        text += &format!(
            " That keeps {} of those away who would come for {}.",
            percent(1.0 - willing),
            money(f64::from(USUAL_TAX))
        );
    } else if willing > 1.0 {
        text += &format!(
            " So {} more want to come than for {}.",
            percent(willing - 1.0),
            money(f64::from(USUAL_TAX))
        );
    }
    if city.hotels().capacity() == 0 {
        return text + " The city has no hotels yet.";
    }
    text += &format!(
        " Hotels can expect {} guests, who pay {} each month.",
        now.guests,
        money(now.revenue)
    );
    // The first of equally good ones is the lowest, which more guests like.
    let forecasts = TAXES.map(|it| (it, city.forecast_room_tax(it)));
    let best = forecasts.into_iter().reduce(|best, it| {
        if it.1.revenue > best.1.revenue {
            it
        } else {
            best
        }
    });
    if let Some((best, forecast)) = best.filter(|it| it.1.revenue > now.revenue) {
        text += &format!(
            " Most money would come from {} a week: {} from {} guests.",
            money(f64::from(best)),
            money(forecast.revenue),
            forecast.guests
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_the_tax_does() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert_eq!(
            text,
            "Each guest pays $2 a week. The city has no hotels yet."
        );
        city.set_room_tax(0).unwrap();
        assert!(status(&city).starts_with("Guests pay no tax. So 20% more want to come"));
        city.set_room_tax(6).unwrap();
        assert!(status(&city).contains("keeps 40% of those away"));
    }
}
