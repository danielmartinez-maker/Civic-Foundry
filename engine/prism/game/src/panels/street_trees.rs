//! Trees along streets, and what they do for the air and against heat.

use prism_city::city::City;

use super::rows::{money, percent};
use crate::numbers::fixed;

/// How much cleaner the air is with trees that far, and how much cooler.
fn effect(city: &City, grown: f64) -> String {
    let index = |grown| city.breathing(&city.air_with_trees(grown)).mean;
    format!(
        "pollution of {} instead of {} in the air at home, and {} °C less heat",
        fixed(index(grown), 1),
        fixed(index(0.0), 1),
        fixed(city.shade_at_home(grown), 1)
    )
}

pub fn status(city: &City) -> String {
    let trees = city.street_trees();
    let price = money(city.street_trees_cost());
    let left = fixed(trees.months_left(), 0);
    let grown = percent(trees.grown());
    let (now, later) = (effect(city, trees.grown()), effect(city, 1.0));
    if trees.are_planted() && trees.grown() >= 1.0 {
        format!("All streets have big trees: {now}. Care costs {price} a month.")
    } else if trees.are_planted() {
        format!(
            "Trees along streets are {grown} grown: {now}. In {left} months: {later}. They cost {price} a month now."
        )
    } else if trees.grown() > 0.0 {
        format!(
            "Nobody cares for the trees along streets, and they slowly die. They are {grown} grown: {now}. Care and new trees would cost {price} a month."
        )
    } else {
        format!(
            "No trees along streets. With them: {later}. They take {left} months to grow and cost {price} a month at first."
        )
    }
}

/// What the player reads after a choice.
pub fn chosen(are_planted: bool) -> &'static str {
    if are_planted {
        "The city plants trees along all streets."
    } else {
        "The city no longer cares for trees along streets."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_trees_do_and_cost() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(text.contains("take 50 months to grow and cost $"), "{text}");
        city.plant_street_trees(true);
        for _ in 0..110 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(
            text.contains("are 4% grown") || text.contains("are 6% grown"),
            "{text}"
        );
        assert!(text.contains(" °C less heat. In "), "{text}");
        city.plant_street_trees(false);
        assert!(status(&city).contains("slowly die"));
        assert_ne!(chosen(true), chosen(false));
    }
}
