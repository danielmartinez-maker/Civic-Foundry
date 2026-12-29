//! What players see of the market for homes. Like the game, a city remembers it from when
//! homes were last priced.

use super::City;
use crate::land_prices::LandPrices;
use crate::redevelopment::Redevelopment;
use crate::residents::{Affordability, Moves};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HousingOutlook {
    pub prices: LandPrices,
    pub affordability: Affordability,
    /// Without its projects, because those are for developers.
    pub redevelopment: Redevelopment,
}

impl City {
    pub fn outlook(&self) -> &HousingOutlook {
        &self.outlook
    }

    /// Finds out who can afford their home, and which homes could make way for others.
    pub(super) fn review_homes(&mut self, person_accessibility: f64) {
        let affordability = self.residents.affordability(&self.households, &self.market);
        self.outlook.redevelopment =
            self.redevelopment_at(&self.outlook.prices, &affordability, person_accessibility);
        self.outlook.affordability = affordability;
    }

    /// Prices homes after a save was loaded, with what landlords found out about the rent.
    pub(super) fn look_around(&mut self) {
        let person_accessibility = self.person_accessibility();
        self.outlook.prices = self.land_prices(person_accessibility);
        self.appraise_homes(person_accessibility);
        self.settle_residents(Moves::IfNeeded);
        self.review_homes(person_accessibility);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
