//! Who goes to which school, as saves have it: `schoolRuns`, absent until schools are measured
//! for the first time.

use serde::{Deserialize, Serialize};

/// The pupils of a home who go to the same school. The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSchoolRun {
    pub x: f64,
    pub y: f64,
    pub school_x: f64,
    pub school_y: f64,
    pub pupils: f64,
}
