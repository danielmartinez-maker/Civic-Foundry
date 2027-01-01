//! Crews that clean dirty ground.

use prism_city::city::City;
use prism_city::ground_cleaning::{PRICE, TAKEN};

use super::rows::{money, percent};

pub fn status(city: &City) -> String {
    let (crews, dirt) = (city.ground_cleaning(), city.dirt_in_the_ground());
    let spots = city.soil().list().count();
    if spots == 0 {
        let paid = if crews.are_paid() {
            " Crews wait, and cost nothing."
        } else {
            ""
        };
        return format!("The ground of the city is clean.{paid}");
    }
    let price = money(dirt * TAKEN * PRICE);
    let spots = if spots == 1 {
        "1 spot".to_owned()
    } else {
        format!("{spots} spots")
    };
    if crews.are_paid() {
        format!(
            "Dirty from sewage: {spots} of the ground. Crews take {} of that each month, for {price} now.",
            percent(TAKEN)
        )
    } else {
        format!(
            "Dirty from sewage: {spots} of the ground. Crews would take {} of that each month, for {price} now.",
            percent(TAKEN)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_how_dirty_the_ground_is() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(status(&city), "The ground of the city is clean.");
        city.clean_ground(true);
        assert!(status(&city).ends_with("Crews wait, and cost nothing."));
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        saved["soil"] = serde_json::json!({ "cells": [
            { "x": 20, "y": 20, "dirt": 1.0 },
            { "x": 30, "y": 20, "dirt": 0.5 },
        ] });
        let city = City::load(saved.to_string().as_bytes()).ok().unwrap();
        let text = status(&city);
        assert!(
            text.starts_with("Dirty from sewage: 2 spots of the ground."),
            "{text}"
        );
        assert!(
            text.contains("take 25% of that each month, for $450 now"),
            "{text}"
        );
    }
}
