//! What sewage costs, and what the city gets for it.

use prism_city::city::City;
use prism_city::sewage_charges::FAIR_PRICE;
use prism_city::utilities::UtilityKind;

use crate::numbers::dollars;

fn money(value: f64) -> String {
    dollars(value, 2)
}

/// Actual volumes from the last committed pass, distinct from the policy for the next one.
pub fn reuse_reading(city: &City) -> String {
    let Some((tick, treated, reclaimed)) = city.water_reuse_reading() else {
        return "Waiting for the next water pass.".to_owned();
    };
    format!(
        "Last water pass (tick {tick}): {treated} units treated, {reclaimed} returned to tanks, {} discharged.",
        treated - reclaimed
    )
}

/// What sewage brings in, compared to what water plants cost.
pub fn status(city: &City) -> String {
    let charges = city.sewage_charges();
    let plants = city.utilities().of_kind(UtilityKind::Water).len();
    let costs = money(plants as f64 * UtilityKind::Water.operating_cost());
    let revenue = city.last_settlement().sewage_revenue;
    let costs = format!("Water plants cost {costs} each month.");
    if charges.price() == 0.0 && revenue == 0.0 && charges.collected() == 0.0 {
        return format!(
            "Sewage is free. {costs} A plant that runs full earns that at {} for each unit.",
            money(FAIR_PRICE)
        );
    }
    let mut text = format!(
        "Last settlement: {} from sewage. Collected since: {}. {costs}",
        money(revenue),
        money(charges.collected())
    );
    if charges.appeal() < 1.0 {
        text += " People find sewage too expensive, so the city is less attractive.";
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_see_what_sewage_brings_in() {
        let mut city = City::living().ok().unwrap();
        let free = status(&city);
        assert!(
            free.starts_with("Sewage is free. Water plants cost $"),
            "{free}"
        );
        assert!(free.ends_with("at $0.25 for each unit."), "{free}");
        city.set_sewage_price(FAIR_PRICE).unwrap();
        for _ in 0..150 {
            city.step().unwrap();
        }
        let revenue = city.last_settlement().sewage_revenue;
        assert!(revenue > 0.0);
        let start = format!("Last settlement: {} from sewage.", money(revenue));
        assert!(status(&city).starts_with(&start), "{}", status(&city));
        assert!(!status(&city).contains("too expensive"));
        city.set_sewage_price(1.0).unwrap();
        assert!(status(&city).contains("too expensive"));
    }
}
