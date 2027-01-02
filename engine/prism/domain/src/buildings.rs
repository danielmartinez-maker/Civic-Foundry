//! Buildings as saves hold them.

use serde::{Deserialize, Serialize};

use crate::cadastre::types::PolygonRing;
use crate::compat::city_save::SavedZoneKind;

/// What floor space is used for, in the order of the names, which is how the
/// game sorts them.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Use {
    Civic,
    HeavyIndustrial,
    Hospitality,
    LightIndustrial,
    Logistics,
    Office,
    Residential,
    Retail,
}

impl Use {
    pub const ALL: [Self; 8] = [
        Self::Civic,
        Self::HeavyIndustrial,
        Self::Hospitality,
        Self::LightIndustrial,
        Self::Logistics,
        Self::Office,
        Self::Residential,
        Self::Retail,
    ];
}

/// A building as the economy sees it: one kind of building on one map cell.
/// Nothing here is checked against the map or the known kinds.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedLotBuilding {
    pub id: String,
    /// The generation of its identity in the high half, and the slot in the low one.
    /// Absent in saves from before, whose buildings get theirs in the order of the save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kernel_id: Option<u64>,
    /// Reduction in assessed value for the pending property tax collection(s).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assessment_discount: Option<u8>,
    /// Two or three approved bills remain. Absent with a discount means one bill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assessment_bills_remaining: Option<u8>,
    pub lot_id: String,
    pub x: f64,
    pub y: f64,
    pub zone: SavedZoneKind,
    pub definition_id: String,
    pub status: LotBuildingStatus,
    pub construction_started_tick: u64,
    pub completion_tick: u64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub commissioning_required: bool,
    #[serde(flatten)]
    pub terms: ProjectTerms,
}

/// Which identities were given to buildings, so that one of a demolished building still
/// names nothing after a city is opened again.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedBuildingIdentity {
    /// How often each slot was given out.
    pub generations: Vec<u32>,
    /// Slots without a building. The last one is given out next.
    pub free: Vec<u32>,
}

/// Who builds, and at what price. Buildings from old saves have none.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTerms {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub developer_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_cost: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_equity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub award_score: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LotBuildingStatus {
    Construction,
    Occupied,
}

/// A building as it stands on its parcels, called `BuildingV2` in the game.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Building {
    pub id: String,
    pub parcel_ids: Vec<String>,
    pub typology_id: String,
    pub footprint: PolygonRing,
    pub gross_floor_area_m2: f64,
    pub usable_floor_area_m2: f64,
    pub height_meters: f64,
    pub stories: u32,
    #[serde(rename = "realizedFAR")]
    pub far: f64,
    pub coverage_ratio: f64,
    pub floors: Vec<Floor>,
    pub status: BuildingStatus,
    pub year_built: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub developer_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
    pub project_cost: f64,
    pub entitlement: Entitlement,
    pub lifecycle: Lifecycle,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<Project>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BuildingStatus {
    Proposed,
    Entitlement,
    Demolition,
    Construction,
    Occupied,
    Renovation,
    Vacant,
    Abandoned,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Floor {
    pub level: u32,
    pub elevation_meters: f64,
    pub gross_area_m2: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usable_area_m2: Option<f64>,
    pub uses: Vec<FloorUse>,
}

/// Part of a floor, measured in usable area.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FloorUse {
    #[serde(rename = "use")]
    pub kind: Use,
    pub floor_area_m2: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub residential_units: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jobs: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotel_rooms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage_capacity: Option<f64>,
}

/// What the building was permitted to be.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entitlement {
    pub approval_tick: u64,
    pub zoning_district_id: String,
    #[serde(rename = "approvedFAR")]
    pub approved_far: f64,
    pub approved_height_meters: f64,
    pub approved_uses: Vec<Use>,
    /// Set if it breaks the rules but may stay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legal_nonconforming: Option<bool>,
}

/// Wear and use. Conditions go from 0 to 100.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lifecycle {
    pub age_ticks: f64,
    pub condition: f64,
    pub structural_condition: f64,
    pub systems_condition: f64,
    pub exterior_condition: f64,
    pub maintenance_backlog: f64,
    pub deferred_maintenance_ticks: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_major_renovation_tick: Option<f64>,
    pub effective_age: f64,
    pub vacancy_duration_ticks: f64,
    pub distress_score: f64,
}

impl Lifecycle {
    pub const NEW: Self = Self {
        age_ticks: 0.0,
        condition: 100.0,
        structural_condition: 100.0,
        systems_condition: 100.0,
        exterior_condition: 100.0,
        maintenance_backlog: 0.0,
        deferred_maintenance_ticks: 0.0,
        last_major_renovation_tick: None,
        effective_age: 0.0,
        vacancy_duration_ticks: 0.0,
        distress_score: 0.0,
    };
}

/// Work in progress on a standing building.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub phase: ProjectPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_tick: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completion_tick: Option<f64>,
    pub progress: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ProjectKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renovation_scope: Option<RenovationScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_condition: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_structural_condition: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_systems_condition: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_exterior_condition: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_effective_age: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination_use: Option<Use>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectPhase {
    None,
    Entitlement,
    Relocation,
    Demolition,
    Foundation,
    Structure,
    Enclosure,
    FitOut,
    LeaseUp,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProjectKind {
    NewBuild,
    Renovation,
    AdaptiveReuse,
    Demolition,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RenovationScope {
    Light,
    Major,
    Gut,
}

fn is_false(value: &bool) -> bool {
    !*value
}
