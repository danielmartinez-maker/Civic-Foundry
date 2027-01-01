//! The radio station of the city, and what it does to voters.

use prism_city::city::City;
use prism_city::city_radio::{ANGER, CALMING};

use super::rows::{money, percent};

pub fn status(city: &City) -> String {
    let price = money(city.radio_price());
    let (calm, anger) = (percent(CALMING), percent(ANGER));
    if city.city_radio().is_on_air() {
        format!(
            "The station of the city tells your side. Front pages of newspapers weigh {calm} less with voters, but what reporters find out costs you {anger} more votes. It costs {price} a month."
        )
    } else {
        format!(
            "A radio station would tell your side for {price} a month. Front pages of newspapers would weigh {calm} less with voters, but what reporters find out would cost you {anger} more votes."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_both_sides_of_it() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("A radio station would tell your side for $"));
        city.run_city_radio(true);
        let text = status(&city);
        assert!(
            text.contains("weigh 50% less") && text.contains("50% more votes"),
            "{text}"
        );
    }
}
