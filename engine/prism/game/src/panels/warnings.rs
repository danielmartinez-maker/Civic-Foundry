//! Sirens and drills, and how much safer they make people.

use prism_city::city::City;
use prism_city::warnings::{FORGOTTEN, LEARNED, MOST, SAFER, SAFER_IN_QUAKES};

use super::rows::{money, percent};

pub fn status(city: &City) -> String {
    let warnings = city.warnings();
    let (share, price) = (warnings.share(), money(city.warnings_price()));
    if share <= 0.0 && !warnings.are_paid() {
        return format!(
            "Nobody warns people. Sirens and drills would cost {price} a month. Then {} more of the residents learn each month what to do, up to {}. Of them, {} fewer are hurt in storms and floods, and {} fewer in earthquakes.",
            percent(LEARNED),
            percent(MOST),
            percent(SAFER),
            percent(SAFER_IN_QUAKES)
        );
    }
    let now = format!(
        "{} of the residents know what to do, so storms and floods hurt {} fewer people, and earthquakes {} fewer.",
        percent(share),
        percent(1.0 - warnings.risk()),
        percent(1.0 - warnings.quake_risk())
    );
    if warnings.are_paid() {
        format!("{now} Sirens and drills cost {price} a month.")
    } else {
        format!(
            "{now} Without drills, {} of them forget it each month.",
            percent(FORGOTTEN)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_how_much_safer_people_are() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("Nobody warns people."));
        city.pay_warnings(true);
        for _ in 0..110 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(
            text.starts_with("20% of the residents") && text.contains("hurt 12% fewer"),
            "{text}"
        );
        city.pay_warnings(false);
        assert!(status(&city).contains("Without drills"));
    }
}
