//! How crowded the city is with visitors, and what a limit on rooms changes.

use prism_city::city::City;
use prism_city::crowds::FINE;

use super::rows::{money, percent};

pub fn status(city: &City) -> String {
    if city.hotels().capacity() == 0 {
        return format!(
            "If a city has more than {} guests for 100 residents, fewer of those who live near hotels vote for the mayor.",
            (FINE * 100.0).round()
        );
    }
    let per_hundred = (city.crowding() * 100.0).round();
    let who = match city.crowd_annoyance() {
        it if it >= 0.005 => format!(
            "In districts with hotels, {} fewer residents would vote for the mayor because of them.",
            percent(it)
        ),
        it if it > 0.0 => "Hardly anybody minds them.".to_owned(),
        _ => "Nobody minds them.".to_owned(),
    };
    let limit = city.hotels().room_limit();
    let tax = city.forecast_room_tax(city.hotels().room_tax()).revenue;
    let tax = format!(
        "With this rule, the room tax brings about {} a month.",
        money(tax)
    );
    let rule = if limit < 100 {
        format!(" Hotels rent out {limit}% of their rooms at most.")
    } else {
        String::new()
    };
    format!("There are {per_hundred} guests for 100 residents. {who}{rule} {tax}")
}

/// What the player reads after a choice.
pub fn chosen(limit: u32) -> String {
    if limit < 100 {
        format!("Hotels rent out {limit}% of their rooms at most from now on.")
    } else {
        "Hotels rent out all of their rooms again.".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::hotels::HotelKind;
    use prism_city::parks::ParkKind;

    #[test]
    fn players_read_how_crowded_it_is() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("If a city has more than 10 guests"));
        city.place_hotel(HotelKind::GrandHotel, 50.0, 40.0)
            .ok()
            .unwrap();
        assert!(status(&city).contains("There are 0 guests for 100 residents. Nobody minds"));
        let places = (0..60).flat_map(|y| (0..60).map(move |x| (f64::from(x), f64::from(y))));
        let parks = places.filter(|&(x, y)| city.place_park(ParkKind::PocketPark, x, y).is_ok());
        assert_eq!(parks.take(10).count(), 10);
        for _ in 0..300 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(
            text.contains("fewer residents would vote for the mayor"),
            "{text}"
        );
        city.limit_rooms(50).ok().unwrap();
        assert!(status(&city).contains("Hotels rent out 50% of their rooms at most."));
    }
}
