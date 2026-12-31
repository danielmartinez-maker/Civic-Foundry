//! How exactly the traffic of this city is worked out.

use super::City;
use crate::levels::Levels;

impl City {
    /// How exactly traffic is worked out in each part of the city.
    pub fn levels(&self) -> Levels {
        Levels::of(self.households.people(), &self.areas, &self.network)
    }
}
