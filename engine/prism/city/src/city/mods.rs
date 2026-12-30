//! What can be in the city, and mods that bring more.

use prism_domain::buildings::Building;
use prism_domain::mods::ModFile;

use super::City;
use crate::building_types::Typology;
use crate::definitions::{Definitions, ModError};

impl City {
    pub fn definitions(&self) -> &'static Definitions {
        self.definitions
    }

    /// Adds what a mod has. It stays for as long as the city, as buildings of it can stand
    /// anywhere.
    pub(super) fn do_add_mod(&mut self, file: &ModFile) -> Result<(), ModError> {
        self.definitions = self.definitions.with(file.clone())?;
        Ok(())
    }

    pub(super) fn typology_of(&self, building: &Building) -> Option<&'static Typology> {
        self.definitions.typology(&building.typology_id)
    }
}
