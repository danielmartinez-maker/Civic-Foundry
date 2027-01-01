//! Electric cars, and the charging points that the city pays for.

use prism_city::city::City;
use prism_city::electric_cars::{CHARGING, GAIN, LOSS, MOST};

use super::rows::{money, percent};

pub fn status(city: &City) -> String {
    let cars = city.electric_cars();
    let (share, price) = (cars.share(), money(city.charging_points_price()));
    if share <= 0.0 && !cars.has_points() {
        return format!(
            "All cars burn fuel. Charging points would cost {price} a month. Then {} more of the cars become electric each month, up to {}. They do not make the air dirty, but homes need up to {} more power.",
            percent(GAIN),
            percent(MOST),
            percent(MOST * CHARGING)
        );
    }
    let now = format!(
        "{} of the cars are electric, and homes need {} more power for them.",
        percent(share),
        percent(share * CHARGING)
    );
    if cars.has_points() {
        format!("{now} Charging points cost {price} a month.")
    } else {
        format!(
            "{now} Without charging points, {} of the cars go back to fuel each month.",
            percent(LOSS)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_charging_points_bring() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("All cars burn fuel. Charging points would cost $"));
        city.pay_charging_points(true);
        for _ in 0..110 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.starts_with("4% of the cars are electric"), "{text}");
        city.pay_charging_points(false);
        assert!(status(&city).contains("go back to fuel"));
    }
}
