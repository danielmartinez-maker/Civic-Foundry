//! What water costs, and what the city gets for it.

use prism_city::city::City;
use prism_city::utilities::UtilityKind;
use prism_city::water_charges::FAIR_PRICE;

use crate::numbers::dollars;

fn money(value: f64) -> String {
    dollars(value, 2)
}

/// What water brings in, compared to what water plants cost.
pub fn status(city: &City) -> String {
    let charges = city.water_charges();
    let plants = city.utilities().of_kind(UtilityKind::Water).len();
    let costs = money(plants as f64 * UtilityKind::Water.operating_cost());
    let revenue = city.last_settlement().water_revenue;
    let costs = format!("Water plants cost {costs} each month.");
    if charges.is_free() && revenue == 0.0 && charges.collected() == 0.0 {
        return format!(
            "Water is free. {costs} A plant that runs full earns that at {} for each unit.",
            money(FAIR_PRICE)
        );
    }
    let mut text = format!(
        "Last settlement: {} from water. Collected since: {}. {costs}",
        money(revenue),
        money(charges.collected())
    );
    if charges.appeal() < 1.0 {
        let why = if charges.price() > FAIR_PRICE {
            "find water too expensive"
        } else {
            "do not like the base fee"
        };
        text += &format!(" People {why}, so the city is less attractive.");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_see_what_water_brings_in() {
        let mut city = City::living().ok().unwrap();
        let free = status(&city);
        assert!(
            free.starts_with("Water is free. Water plants cost $"),
            "{free}"
        );
        assert!(free.ends_with("at $0.25 for each unit."), "{free}");
        city.set_water_price(FAIR_PRICE).unwrap();
        for _ in 0..150 {
            city.step().unwrap();
        }
        let revenue = city.last_settlement().water_revenue;
        assert!(revenue > 0.0);
        let start = format!("Last settlement: {} from water.", money(revenue));
        assert!(status(&city).starts_with(&start), "{}", status(&city));
        assert!(!status(&city).contains("too expensive"));
        city.set_water_price(1.0).unwrap();
        assert!(status(&city).contains("too expensive"));
        city.set_water_price(0.0).unwrap();
        city.set_water_fee(2.0).unwrap();
        assert!(status(&city).contains("do not like the base fee"));
    }
}
