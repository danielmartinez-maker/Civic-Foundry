//! Ground water and the deep wells that pump it.

use prism_city::city::City;
use prism_city::groundwater::PRICE;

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

/// What the player reads after a choice.
pub fn chosen(has_wells: bool) -> &'static str {
    if has_wells {
        "Water plants pump ground water."
    } else {
        "Water plants leave the ground water alone."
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
        assert_ne!(chosen(true), chosen(false));
    }
}
