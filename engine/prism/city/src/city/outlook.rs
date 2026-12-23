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
        let affordability = self.residents.affordability(self.population, &self.market);
        self.outlook.redevelopment =
            self.redevelopment_at(&self.outlook.prices, &affordability, person_accessibility);
        self.outlook.affordability = affordability;
    }

    /// Prices homes after a save was loaded. Until they are priced again, the game leaves
    /// out what landlords found out about the rent.
    pub(super) fn look_around(&mut self) {
        let person_accessibility = self.person_accessibility();
        self.outlook.prices = self.land_prices(person_accessibility);
        self.appraise_homes(person_accessibility, false);
        self.settle_residents(Moves::IfNeeded);
        self.review_homes(person_accessibility);
    }
}
