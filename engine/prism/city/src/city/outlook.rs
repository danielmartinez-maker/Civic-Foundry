//! What players see of the market for homes. Like the game, a city remembers it from when
//! homes were last priced.

use std::sync::Arc;

use super::City;
use super::libraries::Leisure;
use crate::homes::Market;
use crate::land_prices::LandPrices;
use crate::redevelopment::Redevelopment;
use crate::residents::{Affordability, Moves};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HousingOutlook {
    pub prices: LandPrices,
    pub affordability: Affordability,
    /// Without its projects, because those are for developers.
    pub redevelopment: Arc<Redevelopment>,
}

impl City {
    pub fn outlook(&self) -> &HousingOutlook {
        &self.outlook
    }

    /// Finds out who can afford their home, and which homes could make way for others.
    pub(super) fn review_homes(&mut self, person_accessibility: f64) {
        self.review_homes_near(person_accessibility, &self.leisure());
    }

    /// The same, if someone already asked what is near.
    pub(super) fn review_homes_near(&mut self, person_accessibility: f64, leisure: &Leisure) {
        let affordability =
            self.residents
                .affordability(&self.cores, &self.households, &self.market);
        let redevelopment = self.redevelopment_at(
            &self.outlook.prices,
            &affordability,
            person_accessibility,
            leisure,
        );
        self.outlook.redevelopment = Arc::new(redevelopment);
        self.outlook.affordability = affordability;
    }

    /// Prices homes after a save was loaded, with what landlords found out about the rent.
    pub(super) fn look_around(&mut self) {
        let person_accessibility = self.person_accessibility();
        self.outlook.prices = self.land_prices(person_accessibility);
        self.appraise_homes(person_accessibility, &self.leisure());
        self.settle_residents(Moves::IfNeeded);
        self.review_homes(person_accessibility);
    }

    /// Goes on with the prices of homes that a save has. Nobody moves.
    pub(super) fn recall_prices(&mut self, market: Market) {
        let person_accessibility = self.person_accessibility();
        self.outlook.prices = self.land_prices(person_accessibility);
        self.market = market.into();
        self.residents.recount(&self.households, &self.market);
        self.review_homes(person_accessibility);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;

    #[test]
    fn homes_cost_the_same_after_loading() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..1_000 {
            city.step().unwrap();
        }
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let again = City::load(&save).ok().unwrap();
        let affordable = |city: &City| {
            let opinion = city.public_opinion().city.unwrap();
            opinion.of(crate::opinion::Concern::Homes).satisfaction
        };
        let (before, after) = (affordable(&city), affordable(&again));
        assert!((before - after).abs() < 0.03, "{before} {after}");
    }

    #[test]
    fn a_loaded_city_has_the_prices_of_the_one_that_was_saved() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..200 {
            city.step().unwrap();
            let again = City::load(&serde_json::to_vec(&city.saved()).unwrap())
                .ok()
                .unwrap();
            assert!(city.market == again.market, "tick {}", city.tick);
        }
    }

    #[test]
    fn homes_get_new_prices_if_a_save_has_none() {
        let city = City::living().ok().unwrap();
        let mut save = serde_json::to_value(city.saved()).unwrap();
        assert!(save.as_object_mut().unwrap().remove("homePrices").is_some());
        let again = City::load(&serde_json::to_vec(&save).unwrap())
            .ok()
            .unwrap();
        assert_eq!(again.market.offers().len(), city.market.offers().len());
    }

    #[test]
    fn saves_with_prices_that_cannot_be_do_not_load() {
        let city = City::living().ok().unwrap();
        let save = serde_json::to_value(city.saved()).unwrap();
        let load = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut save = save.clone();
            change(&mut save["homePrices"]);
            City::load(&serde_json::to_vec(&save).unwrap()).err()
        };
        assert_eq!(load(&|_| {}), None);
        let wrong = Some(CityError::Damaged("home prices"));
        for (field, value) in [
            ("interestRate", (-0.1).into()),
            ("raise", (-0.1).into()),
            ("forChild", (-1.0).into()),
            ("wages", vec![0.0, 0.0].into()),
            ("wages", vec![0.0, 0.0, -1.0].into()),
        ] {
            assert_eq!(
                load(&|it| it[field] = serde_json::Value::clone(&value)),
                wrong,
                "{field}"
            );
        }
        for (field, value) in [("x", -1.0), ("y", 0.5), ("rent", -1.0), ("mostRent", -1.0)] {
            assert_eq!(
                load(&|it| it["buildings"][0][field] = value.into()),
                wrong,
                "{field}"
            );
        }
        let twice = load(&|it| {
            let homes = it["buildings"].as_array_mut().unwrap();
            homes.push(homes[0].clone());
        });
        assert_eq!(twice, wrong);
    }
}
