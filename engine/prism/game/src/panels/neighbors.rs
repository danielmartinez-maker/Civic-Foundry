//! What towns in the region take in taxes, compared with the city.

use prism_city::city::City;
use prism_city::neighbors::Neighbors;

use super::elections::months;
use crate::numbers::plain;

/// Rates can be half a percent.
fn rate(share: f64) -> String {
    plain((share * 1000.0).round() / 10.0) + "%"
}

/// What to say about a tax rate of the city next to that of other towns.
fn compared(rate: f64, elsewhere: f64) -> &'static str {
    if rate > elsewhere + 0.001 {
        "more than they would there"
    } else if rate < elsewhere - 0.001 {
        "less than they would there"
    } else {
        "as much as there"
    }
}

pub fn status(city: &City) -> String {
    let Neighbors {
        homes,
        firms,
        until,
    } = city.neighbors();
    let rates = city.taxes().rates();
    let own = f64::midpoint(rates.commercial, rates.industrial);
    format!(
        "Towns nearby take {} of homes and {} of shops and industry. In your city, residents pay {} and firms pay {}. The more towns take, the more people and firms want to come to you. They decide again in {}.",
        rate(homes),
        rate(firms),
        compared(rates.residential, homes),
        compared(own, firms),
        months(until - city.tick)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_other_towns_take() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(
            text.contains("take 10% of homes and 10% of shops"),
            "{text}"
        );
        assert!(text.contains("residents pay as much as there"), "{text}");
        while city.neighbors().homes < 0.12 {
            city.tick += 1200;
        }
        let text = status(&city);
        assert!(
            text.contains("residents pay less than they would there"),
            "{text}"
        );
    }
}
