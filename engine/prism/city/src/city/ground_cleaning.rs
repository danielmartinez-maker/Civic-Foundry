//! Crews that take dirt out of the ground which sewage left there.

use prism_domain::ground_cleaning::SavedGroundCleaning;

use super::City;
use super::features::InCity;
use crate::features::Feature;

/// What it costs to clean a cell that is as dirty as it can be.
pub const PRICE: f64 = 1_200.0;
/// The share of the dirt that crews take in a month.
pub const TAKEN: f64 = 0.25;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroundCleaning {
    are_paid: bool,
    /// In the last month, in cells that are as dirty as they can be.
    cleaned: f64,
}

impl Feature for GroundCleaning {
    type Saved = SavedGroundCleaning;
    /// How much dirt there is.
    type Reads = f64;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedGroundCleaning { are_paid, cleaned } = saved;
        Self { are_paid, cleaned }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedGroundCleaning {
            are_paid: self.are_paid,
            cleaned: self.cleaned,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        self.cleaned.is_finite() && self.cleaned >= 0.0
    }

    fn pass_month(&mut self, dirt: f64) -> f64 {
        self.cleaned = if self.are_paid { dirt * TAKEN } else { 0.0 };
        self.cleaned * PRICE
    }
}

impl InCity for GroundCleaning {
    fn read(&self, city: &City) -> f64 {
        city.dirt_in_the_ground()
    }
}

impl GroundCleaning {
    pub fn are_paid(&self) -> bool {
        self.are_paid
    }

    /// What crews took in the last month, in cells that are as dirty as they can be.
    pub fn cleaned(&self) -> f64 {
        self.cleaned
    }
}

impl City {
    pub fn ground_cleaning(&self) -> &GroundCleaning {
        &self.features.ground_cleaning
    }

    pub(super) fn do_clean_ground(&mut self, are_paid: bool) {
        self.features.ground_cleaning.are_paid = are_paid;
    }

    /// How dirty all cells are together. One that is as dirty as it can be counts as 1.
    pub fn dirt_in_the_ground(&self) -> f64 {
        self.soil().list().map(|(_, dirt)| dirt).sum()
    }

    /// The share of the dirt that crews take this month.
    pub(super) fn dirt_taken(&self) -> f64 {
        if self.ground_cleaning().are_paid {
            TAKEN
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    /// A city with ground that is as dirty as it can be.
    fn dirty() -> City {
        let mut saved = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        saved["soil"] = serde_json::json!({ "cells": [
            { "x": 20, "y": 20, "dirt": 1.0 },
            { "x": 30, "y": 20, "dirt": 1.0 },
        ] });
        City::load(saved.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn crews_clean_sooner_than_rain_does() {
        let mut city = dirty();
        let mut other = city.clone();
        city.clean_ground(true);
        pass(&mut city, 200);
        pass(&mut other, 200);
        let (with, without) = (city.dirt_in_the_ground(), other.dirt_in_the_ground());
        assert!(with < without * 0.5, "{with} {without}");
        assert!(city.ground_cleaning().cleaned() > 0.0);
        assert!(city.treasury.balance() < other.treasury.balance());
        assert_eq!(other.ground_cleaning().cleaned(), 0.0);
    }

    #[test]
    fn they_cost_nothing_where_the_ground_is_clean() {
        let mut crews = GroundCleaning {
            are_paid: true,
            cleaned: 1.0,
        };
        assert_eq!(crews.pass_month(0.0), 0.0);
        assert_eq!(crews.cleaned(), 0.0);
        assert_eq!(crews.pass_month(4.0), 4.0 * TAKEN * PRICE);
        crews.are_paid = false;
        assert_eq!(crews.pass_month(4.0), 0.0);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = dirty();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"groundCleaning\""));
        city.clean_ground(true);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["groundCleaning"]["cleaned"] = serde_json::json!(-1.0);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("ground_cleaning")));
    }
}
