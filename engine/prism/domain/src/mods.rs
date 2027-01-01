//! Files with things for the game: its own, and those of mods. Saves have the mods of their
//! city as `mods`, absent if there are none, so that a save never lacks anything.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::areas::AreaRules;
use crate::buildings::Use;
use crate::compat::city_save::SavedZoneKind;
use crate::economy::{FirmKind, Sector};

/// The only format of these files so far.
pub const FORMAT: u32 = 1;

/// A mod. The numbers and names are not checked here.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModFile {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    /// Mods that the city must have before it can get this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<NeededMod>,
    /// The ids of mods that the city must not have.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buildings: Vec<BuildingFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goods: Vec<GoodFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trades: Vec<TradeFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub policies: Vec<PolicyFile>,
}

/// A mod that another one needs.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NeededMod {
    pub id: String,
    /// The oldest version that will do, such as `1.2`. Absent if any will.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// The game's own things. Mods cannot have sectors.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StockFile {
    pub format: u32,
    pub buildings: Vec<BuildingFile>,
    pub goods: Vec<GoodFile>,
    pub trades: Vec<TradeFile>,
    pub sectors: Vec<SectorFile>,
    pub policies: Vec<PolicyFile>,
}

/// Something that firms buy, make or sell.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GoodFile {
    pub id: String,
    pub name: String,
    /// What a unit usually costs, in dollars.
    pub price: f64,
}

/// Goods that a firm uses or makes in a cycle of work.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FlowFile {
    pub good: String,
    pub units: f64,
}

/// A line of business.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TradeFile {
    pub id: String,
    pub name: String,
    /// Which firms do it. That decides in which buildings, in which sectors and with whom
    /// they compete.
    pub kind: FirmKind,
    pub jobs: u32,
    pub productivity: f64,
    /// Units of each good for which there is room.
    pub storage: f64,
    /// Units that a firm would like to have, by good.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stock: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uses: Option<FlowFile>,
    /// Shops only sell what they use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub makes: Option<FlowFile>,
    /// What customers pay in a cycle for the work of each job, besides goods.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fees: f64,
}

fn is_zero(number: &f64) -> bool {
    *number == 0.0
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SectorFile {
    pub id: Sector,
    pub kind: FirmKind,
    /// Share of jobs that need each skill, the simplest first.
    pub skills: [f64; 3],
    pub price_multiplier: f64,
    pub wage_multiplier: f64,
    pub rent_per_job: f64,
    pub capex_per_job: f64,
    pub energy_intensity: f64,
}

/// A set of rules for policy areas that goes well together.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyFile {
    pub id: String,
    pub name: String,
    pub about: String,
    pub rules: AreaRules,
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
