//! Numbers for each use of floor space.

use prism_domain::buildings::Use;
use serde::ser::{Serialize, SerializeMap, Serializer};

/// A number for each use. Uses that are not mentioned have 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ByUse([f64; Use::ALL.len()]);

impl ByUse {
    pub const fn new(values: &[(Use, f64)]) -> Self {
        let mut result = Self([0.0; Use::ALL.len()]);
        let mut index = 0;
        while index < values.len() {
            result.0[values[index].0 as usize] = values[index].1;
            index += 1;
        }
        result
    }

    pub const fn get(&self, wanted: Use) -> f64 {
        self.0[wanted as usize]
    }

    pub const fn set(&mut self, wanted: Use, value: f64) {
        self.0[wanted as usize] = value;
    }

    /// The uses with more than 0, in order.
    pub fn positive(&self) -> impl Iterator<Item = (Use, f64)> {
        Use::ALL
            .into_iter()
            .map(|each| (each, self.get(each)))
            .filter(|&(_, value)| value > 0.0)
    }
}

impl Serialize for ByUse {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        for (each, value) in self.positive() {
            map.serialize_entry(&each, &value)?;
        }
        map.end()
    }
}
