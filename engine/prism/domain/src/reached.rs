//! How well journeys from and to each part of the city went, as saves have it: `reached`,
//! absent if nobody has traveled since this is kept.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here. By block of the map, row by row: how many people, and how
/// many of them got where they wanted to, where a slow journey counts as a part of one.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedReached {
    pub from: Vec<[f64; 2]>,
    pub to: Vec<[f64; 2]>,
}
