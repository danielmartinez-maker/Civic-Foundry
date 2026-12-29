//! How near places are to jobs and to people, as saves have it: `nearness`, absent if it was
//! never measured.

use serde::{Deserialize, Serialize};

/// The numbers are not checked here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SavedNearness {
    /// The share of all jobs that is near, from 0 to 1, by block of the map, row by row. Blocks
    /// without a street have none.
    pub jobs: Vec<Option<f64>>,
    /// The same of all residents.
    pub people: Vec<Option<f64>>,
}
