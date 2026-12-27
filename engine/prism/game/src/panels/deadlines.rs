//! What deadlines for permits do and cost.

use prism_city::city::City;
use prism_city::deadlines::PRICE;

use super::rows::money;

pub fn status(city: &City) -> String {
    let deadlines = city.deadlines();
    let price = money(PRICE);
    if deadlines.are_set() {
        return format!(
            "The city decides about new projects in half of the time, for {price} each. Not paid yet: {}.",
            money(deadlines.owed())
        );
    }
    format!(
        "The city could decide about new projects in half of the time, so that homes and shops come sooner. Extra staff would cost {price} for each. Projects that wait already go on as they are."
    )
}

/// What the player reads after a choice.
pub fn chosen(are_set: bool) -> &'static str {
    if are_set {
        "The city now decides about permits in half of the time."
    } else {
        "The city takes its time for permits again."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A town where many want to build.
    fn town() -> City {
        let line = include_str!("../../tests/saves/towns.jsonl").lines().next();
        let line: serde_json::Value = serde_json::from_str(line.unwrap()).unwrap();
        City::load(line["save"].to_string().as_bytes())
            .ok()
            .unwrap()
    }

    #[test]
    fn the_city_pays_extra_staff_for_each_new_project() {
        let mut city = town();
        assert!(status(&city).contains("Extra staff would cost $250 for each."));
        city.set_deadlines(true);
        let (mut paid, mut owed) = (0.0, 0.0);
        let before = city.property().permits.filed();
        for _ in 0..300 {
            city.step().ok().unwrap();
            let now = city.deadlines().owed();
            if now < owed {
                paid += owed;
            }
            owed = now;
        }
        let filed = city.property().permits.filed() - before;
        assert!(filed > 0);
        assert_eq!(paid + owed, filed as f64 * PRICE);
        assert!(status(&city).starts_with("The city decides about new projects in half"));
    }
}
