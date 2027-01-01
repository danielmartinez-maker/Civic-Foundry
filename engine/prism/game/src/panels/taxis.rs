//! Taxis, and how many people take them.

use prism_city::city::City;
use prism_city::taxis::{FARE, FARE_PER_CELL, Licenses};

use crate::numbers::grouped;

pub fn status(city: &City) -> String {
    let taxis = city.taxis();
    let rides = taxis.last_rides();
    let fare = format!("${FARE:.2} and ${FARE_PER_CELL:.2} for each cell");
    let last = match rides.round() as u64 {
        0 => String::new(),
        1 => " Last month, 1 person took one.".to_owned(),
        _ => format!(" Last month, {} people took one.", grouped(rides, 0, 0)),
    };
    let now = match taxis.licenses() {
        Licenses::None => format!(
            "There are no taxis. With licenses, everybody could call one for {fare}. They need no place to park, but they fill streets like other cars, and take passengers from transit."
        ),
        Licenses::Few => {
            format!("There are few taxis, so people wait a while. A ride costs {fare}.")
        }
        Licenses::Many => {
            format!("There are many taxis, so people hardly wait. A ride costs {fare}.")
        }
    };
    now + &last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_taxis_do() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(
            text.starts_with("There are no taxis.") && text.contains("$1.00 and $0.10"),
            "{text}"
        );
        city.license_taxis(Licenses::Many);
        for _ in 0..200 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(
            text.contains("many taxis") && text.contains("took one."),
            "{text}"
        );
    }
}
