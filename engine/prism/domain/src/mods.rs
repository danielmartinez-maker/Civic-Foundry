//! Files with things for the game: its own, and those of mods. Saves have the mods of their
//! city as `mods`, absent if there are none, so that a save never lacks anything.

use serde::{Deserialize, Serialize};

use crate::buildings::Use;
use crate::compat::city_save::SavedZoneKind;

/// The only format of these files so far.
pub const FORMAT: u32 = 1;

/// A mod, or the game's own things. The numbers and names are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModFile {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buildings: Vec<BuildingFile>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Size {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UseShare {
    #[serde(rename = "use")]
    pub kind: Use,
    /// Of the floor area.
    pub share: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Stories {
    pub least: u32,
    pub usual: u32,
    pub most: u32,
}

/// A kind of building.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuildingFile {
    pub id: String,
    pub name: String,
    pub zone: SavedZoneKind,
    pub intensity: Size,
    pub resident_capacity: u32,
    pub job_capacity: u32,
    pub uses: Vec<UseShare>,
    pub stories: Stories,
    pub construction_ticks: u32,
    pub base_construction_cost: f64,
    pub soft_cost_ratio: f64,
    pub complexity_factor: f64,
    /// In a month, for each resident or job.
    pub base_rent: f64,
    pub operating_expense_ratio: f64,
    pub base_vacancy: f64,
    pub base_cap_rate: f64,
    pub risk_weight: f64,
    pub tax_base: f64,
    pub power_demand: f64,
    pub water_demand: f64,
    pub garbage_generation: f64,
    pub minimum_access: f64,
    pub minimum_utility_ratio: f64,
    pub minimum_service_quality: f64,
    /// Share of the floor area that can be used.
    pub efficiency_ratio: f64,
    pub conversion_suitability: f64,
}
