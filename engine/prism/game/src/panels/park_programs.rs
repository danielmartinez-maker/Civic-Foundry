//! Sports and classes in parks, and what they cost and bring.

use prism_city::city::City;
use prism_city::park_programs::{GAIN, WEAR};

use super::rows::{money, percent};

pub fn status(city: &City) -> String {
    if city.parks().list().next().is_none() {
        return "The city has no parks where it could offer something.".to_owned();
    }
    let price = money(city.park_programs_price());
    let (gain, wear) = (percent(GAIN), percent(WEAR));
    if city.park_programs().are_offered() {
        format!(
            "Parks are worth {gain} more to people who live near, and visitors wear them down {wear} faster. Programs cost {price} a month."
        )
    } else {
        format!(
            "Programs would cost {price} a month. Parks would be worth {gain} more to people who live near, but visitors would wear them down {wear} faster."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::parks::ParkKind;

    #[test]
    fn players_read_what_programs_cost_and_bring() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).contains("no parks"));
        let size = 0..64;
        let is_built = size.clone().any(|y| {
            let x = size.clone().find(|&x| {
                city.place_park(ParkKind::PocketPark, f64::from(x), f64::from(y))
                    .is_ok()
            });
            x.is_some()
        });
        assert!(is_built);
        assert!(status(&city).starts_with("Programs would cost $18 a month."));
        city.offer_park_programs(true);
        assert!(status(&city).ends_with("Programs cost $18 a month."));
    }
}
