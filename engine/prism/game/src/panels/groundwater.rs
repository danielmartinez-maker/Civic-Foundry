//! Ground water and the deep wells that pump it.

use prism_city::city::City;
use prism_city::groundwater::{Groundwater, PRICE};

use super::budget::plural;
use super::rows::{money, percent};
use crate::numbers::{fixed, grouped};

pub fn status(city: &City) -> String {
    let water = city.groundwater();
    let level = percent(water.level());
    let plants = city.water_plants();
    if plants == 0 {
        return format!("Ground water: {level}. Only water plants can have deep wells.");
    }
    if water.site_rated() {
        let eligible = city.site_well_outlook();
        let units = grouped(eligible as f64, 0, 0);
        let price = money(PRICE * plants as f64);
        let change = Groundwater::change_site(eligible, city.dryness()) * 100.0;
        let trend = fixed(change, 1);
        let forecast = if water.has_wells() {
            "Current eligible site-rated deep wells"
        } else {
            "If drilled, eligible site-rated deep wells"
        };
        return format!(
            "Ground water: {level}. {forecast} can deliver {units} units/pass. Installed wells cost {price} a month when drilled. Projected regional stock change with wells: {trend} percentage points/month (bounded 0–100%). Only connected working plants and clean yield count."
        );
    }
    let units = grouped(water.units() as f64 * plants as f64, 0, 0);
    let price = money(PRICE * plants as f64);
    let change = water.change(plants, city.dryness()) * 100.0;
    let trend = if change < 0.0 {
        format!("The ground loses {}% a month.", fixed(-change, 1))
    } else {
        "Rain brings back as much.".to_owned()
    };
    let count = plural(plants, "water plant", "water plants");
    if water.has_wells() {
        format!(
            "Ground water: {level}. Deep wells at {count} bring {units} more units for {price} a month. {trend} Below 50% they bring less."
        )
    } else {
        let trend = trend
            .replace("loses", "would lose")
            .replace("brings", "would bring");
        format!(
            "Ground water: {level}. Deep wells at {count} would bring {units} more units for {price} a month, also in a drought. {trend} Below 50% they bring less."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_wells_bring_and_what_is_left() {
        let empty = City::starter().ok().unwrap();
        let text = status(&empty);
        assert!(text.starts_with("Ground water: 100%. "), "{text}");
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(text.contains(" would bring "), "{text}");
        city.drill_wells(true);
        let text = status(&city);
        assert!(
            text.contains(" bring ") && !text.contains("would"),
            "{text}"
        );
    }
}
