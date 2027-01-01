//! Forests of the city.

use prism_city::city::City;
use prism_city::woods::{WORTH, cut};
use prism_domain::woods::Cutting;

use super::budget::plural;
use super::rows::{money, percent};

pub fn status(city: &City) -> String {
    let woods = city.woods();
    let cells = city.empty_land().forest;
    if cells == 0 {
        return "No forest is left on the land of the city.".to_owned();
    }
    let land = plural(cells, "cell", "cells");
    let stock = percent(woods.stock());
    if woods.cutting() != Cutting::None {
        return format!(
            "{land} of forest. {stock} of the trees stand. The city got {} for wood last month.",
            money(woods.earned())
        );
    }
    let worth = cells as f64 * WORTH * woods.stock();
    format!(
        "{land} of forest. {stock} of the trees stand. Careful cutting would bring {} in the first month and heavy cutting {}.",
        money(worth * cut(Cutting::Careful)),
        money(worth * cut(Cutting::Heavy))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_how_many_trees_stand() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        if city.empty_land().forest == 0 {
            assert!(text.starts_with("No forest"));
        } else {
            assert!(
                text.contains("100% of the trees stand. Careful cutting"),
                "{text}"
            );
            city.cut_woods(Cutting::Heavy);
            assert!(status(&city).contains("The city got $0 for wood last month."));
        }
    }
}
