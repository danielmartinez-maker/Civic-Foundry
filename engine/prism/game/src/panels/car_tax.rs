//! What people pay for their cars, and how many they keep.

use prism_city::car_tax::price;
use prism_city::city::City;
use prism_domain::car_tax::CarRate;

use super::rows::{integer, money};

pub fn status(city: &City) -> String {
    let usual = city.cars_at(CarRate::None);
    let line = |rate| {
        let cars = city.cars_at(rate);
        format!(
            "{} a month for each car brings {} and leaves {} of {} cars",
            money(price(rate)),
            money(cars * price(rate)),
            integer(cars),
            integer(usual)
        )
    };
    match city.car_tax().rate() {
        CarRate::None => format!(
            "People here have {} cars. With a tax of {}. With one of {}.",
            integer(usual),
            line(CarRate::Low),
            line(CarRate::High)
        ),
        rate => format!("{}.", line(rate)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_a_tax_brings() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).contains("With a tax of $10 a month for each car brings $"));
        city.tax_cars(CarRate::High);
        let text = status(&city);
        assert!(
            text.starts_with("$25 a month for each car brings $"),
            "{text}"
        );
    }
}
