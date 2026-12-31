//! What lights in parks cost and do.

use prism_city::city::City;
use prism_city::city::park_lights::PRICE;

use super::budget::plural;
use super::rows::money;
use crate::numbers::fixed;

pub fn status(city: &City) -> String {
    let count = city.parks().list().count();
    let are_lit = city.has_park_lights();
    if count == 0 {
        let then = if are_lit {
            "New ones will have light, each"
        } else {
            "Each could have light"
        };
        return format!(
            "There are no parks yet. {then} for {} a month.",
            money(PRICE)
        );
    }
    let safer = fixed(city.safer_with_lights() * 100.0, 1);
    let parks = plural(count, "park", "parks");
    let price = money(city.lights_price());
    if are_lit {
        format!(
            "{parks} have light at night for {price} a month. The police have {safer}% less to do at homes, most of it near parks."
        )
    } else {
        format!(
            "Light in {parks} would cost {price} a month. The police would have {safer}% less to do at homes, most of it near parks."
        )
    }
}

/// What the player reads after a choice.
pub fn chosen(are_lit: bool) -> &'static str {
    if are_lit {
        "Parks have light at night."
    } else {
        "Parks are dark at night."
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::parks::ParkKind;

    #[test]
    fn players_read_what_light_costs_and_changes() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("There are no parks yet. Each could have light for $40"));
        let places = (0..60).flat_map(|y| (0..60).map(move |x| (f64::from(x), f64::from(y))));
        let parks = places.filter(|&(x, y)| city.place_park(ParkKind::PocketPark, x, y).is_ok());
        assert_eq!(parks.take(3).count(), 3);
        let text = status(&city);
        assert!(
            text.starts_with("Light in 3 parks would cost $120 a month."),
            "{text}"
        );
        city.light_parks(true);
        assert!(status(&city).starts_with("3 parks have light at night for $120 a month."));
    }
}
