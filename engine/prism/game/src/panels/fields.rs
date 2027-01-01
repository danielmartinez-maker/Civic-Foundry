//! Empty land that farmers lease.

use prism_city::city::City;
use prism_city::fields::LEASE;
use prism_domain::fields::Crops;

use super::rows::{money, percent};

pub fn status(city: &City) -> String {
    let fields = city.fields();
    let area = city.empty_land().fields;
    if area == 0.0 {
        return "The city has no empty land where anything would grow.".to_owned();
    }
    if fields.crops() == Crops::None {
        let soil = if fields.fertility() < 1.0 {
            format!(
                " The soil still recovers and gives {}.",
                percent(fields.fertility())
            )
        } else {
            String::new()
        };
        return format!(
            "Farmers would pay about {} a month for the empty land of the city, more in autumn and nothing in winter.{soil}",
            money(area * LEASE * fields.fertility())
        );
    }
    let mut text = format!(
        "Farmers paid {} last month. The soil gives {} of what it could.",
        money(fields.earned()),
        percent(fields.fertility())
    );
    if city.dryness() > 0.0 {
        text += if !fields.are_watered() {
            " It is too dry for the fields."
        } else if needs_all_water(city) {
            " There is no water left for the fields, as people need all of it."
        } else {
            " The fields get water in this drought."
        };
    }
    text
}

fn needs_all_water(city: &City) -> bool {
    let water = city.water_outlook(None);
    water.makes <= water.needs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_empty_land_brings() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("Farmers would pay about $"));
        city.lease_fields(Crops::Grain);
        let text = status(&city);
        assert!(
            text.contains("Farmers paid $0 last month. The soil gives 100%"),
            "{text}"
        );
    }
}
