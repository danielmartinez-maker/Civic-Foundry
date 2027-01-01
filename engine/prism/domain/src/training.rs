//! What workers learned, as saves have it: `training`, absent if there never was a college.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedCourse {
    Trades,
    Degrees,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedCollege {
    pub x: f64,
    pub y: f64,
    pub course: SavedCourse,
    pub places: u32,
    /// How many came the last time.
    pub students: f64,
    /// What a student pays each month, in dollars. Absent for nothing.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tuition: u32,
    /// Whether those from poor homes come for free. Absent if not.
    #[serde(default, skip_serializing_if = "is_false")]
    pub scholarships: bool,
    /// How many of those who came the last time did not have to pay. Absent for nobody.
    #[serde(default, skip_serializing_if = "is_nobody")]
    pub helped: f64,
}

/// The numbers are not checked here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedTraining {
    /// Absent if there is none now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub college: Option<SavedCollege>,
    /// Workers who learned a trade, and those who have a degree.
    pub graduates: [f64; 2],
    /// Whether the city helps people with skills to move there. Absent if not.
    #[serde(default, skip_serializing_if = "is_false")]
    pub recruits: bool,
    /// Whether the city pays firms that take apprentices. Absent if not.
    #[serde(default, skip_serializing_if = "is_false")]
    pub apprentices: bool,
    /// Whether the city pays graduates without a fitting job to stay. Absent if not.
    #[serde(default, rename = "stayGrants", skip_serializing_if = "is_false")]
    pub stay_grants: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "Serde passes a reference."
)]
fn is_nobody(people: &f64) -> bool {
    *people == 0.0
}

fn is_zero(dollars: &u32) -> bool {
    *dollars == 0
}
