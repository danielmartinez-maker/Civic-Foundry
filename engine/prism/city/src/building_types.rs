//! The kinds of buildings.

use prism_domain::buildings::Use;
use serde::Serialize;

use crate::uses::ByUse;
use crate::zones::ZoneKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Intensity {
    Low,
    Medium,
    High,
}

/// A building as the market sees it. It takes up one map cell.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Definition {
    pub id: &'static str,
    pub zone: ZoneKind,
    pub intensity: Intensity,
    pub construction_ticks: u32,
    pub resident_capacity: u32,
    pub job_capacity: u32,
    pub power_demand: f64,
    pub water_demand: f64,
    pub garbage_generation: f64,
    pub tax_base: f64,
    pub base_construction_cost: f64,
    pub soft_cost_ratio: f64,
    pub base_rent: f64,
    pub operating_expense_ratio: f64,
    pub base_vacancy: f64,
    pub base_cap_rate: f64,
    pub minimum_access: f64,
    pub minimum_utility_ratio: f64,
    pub minimum_service_quality: f64,
    pub complexity_factor: f64,
    pub risk_weight: f64,
}

impl Definition {
    /// Whether people live there.
    pub const fn has_homes(&self) -> bool {
        self.resident_capacity > 0
    }

    /// Whether it has homes above shops or offices.
    pub const fn is_mixed(&self) -> bool {
        self.has_homes() && self.job_capacity > 0
    }

    /// Floor area that these residents and jobs need, in square meters.
    pub const fn reference_area(&self) -> f64 {
        let area = self.resident_capacity * 32 + self.job_capacity * 28;
        if area > 120 { area as f64 } else { 120.0 }
    }

    pub fn by_id(id: &str) -> Option<&'static Self> {
        DEFINITIONS.iter().find(|definition| definition.id == id)
    }
}

/// A building as it stands on its parcel.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Typology {
    pub id: &'static str,
    pub definition: Option<&'static Definition>,
    pub primary_use: Use,
    pub allowed_uses: &'static [Use],
    pub default_use_mix: ByUse,
    pub preferred_stories: u32,
    pub min_stories: u32,
    pub max_stories: u32,
    #[serde(rename = "floorToFloorHeightMeters")]
    pub floor_height_meters: f64,
    /// Share of the floor area that can be used.
    pub efficiency_ratio: f64,
    pub cost_per_m2: f64,
    pub maintenance_cost_per_m2: f64,
    pub construction_ticks_per_1000_m2: f64,
    #[serde(rename = "averageResidentialUnitAreaM2")]
    pub residential_unit_area_m2: f64,
    #[serde(rename = "jobsPer1000M2ByUse")]
    pub jobs_per_1000_m2: ByUse,
    pub power_demand_per_1000_m2: f64,
    pub water_demand_per_1000_m2: f64,
    pub garbage_per_1000_m2: f64,
    pub tax_base_per_m2: f64,
    /// The same for every use it allows.
    pub base_rent_per_m2: f64,
    pub operating_expense_ratio: f64,
    pub base_vacancy: f64,
    pub base_cap_rate: f64,
    pub minimum_access: f64,
    pub minimum_utility_ratio: f64,
    pub minimum_service_quality: f64,
    pub complexity_factor: f64,
    pub risk_weight: f64,
    pub conversion_suitability: f64,
}

impl Typology {
    pub fn by_id(id: &str) -> Option<&'static Self> {
        TYPOLOGIES.iter().find(|typology| typology.id == id)
    }

    pub fn of(definition: &Definition) -> &'static Self {
        TYPOLOGIES
            .iter()
            .find(|typology| {
                typology
                    .definition
                    .is_some_and(|known| known.id == definition.id)
            })
            .expect("every definition has a typology")
    }

    const fn from_definition(
        id: &'static str,
        definition: &'static Definition,
        primary_use: Use,
        allowed_uses: &'static [Use],
        default_use_mix: ByUse,
        [preferred_stories, min_stories, max_stories]: [u32; 3],
        efficiency_ratio: f64,
    ) -> Self {
        let area = definition.reference_area();
        let mut jobs_per_1000_m2 = ByUse::new(&[
            (Use::Retail, 28.0),
            (Use::Office, 45.0),
            (Use::Hospitality, 22.0),
            (Use::LightIndustrial, 18.0),
            (Use::HeavyIndustrial, 12.0),
            (Use::Logistics, 9.0),
            (Use::Civic, 25.0),
        ]);
        if definition.job_capacity > 0 && !matches!(primary_use, Use::Residential) {
            let jobs = definition.job_capacity as f64 / area * 1_000.0;
            jobs_per_1000_m2.set(primary_use, jobs);
        }
        let maintenance = definition.base_construction_cost * 0.018 / area;
        Self {
            id,
            definition: Some(definition),
            primary_use,
            allowed_uses,
            default_use_mix,
            preferred_stories,
            min_stories,
            max_stories,
            floor_height_meters: if preferred_stories >= 8 { 3.4 } else { 3.2 },
            efficiency_ratio,
            cost_per_m2: definition.base_construction_cost / area,
            maintenance_cost_per_m2: if maintenance > 1.0 { maintenance } else { 1.0 },
            construction_ticks_per_1000_m2: definition.construction_ticks as f64 / area * 1_000.0,
            residential_unit_area_m2: 82.0,
            jobs_per_1000_m2,
            power_demand_per_1000_m2: definition.power_demand / area * 1_000.0,
            water_demand_per_1000_m2: definition.water_demand / area * 1_000.0,
            garbage_per_1000_m2: definition.garbage_generation / area * 1_000.0,
            tax_base_per_m2: definition.tax_base / area,
            base_rent_per_m2: definition.base_rent / area,
            operating_expense_ratio: definition.operating_expense_ratio,
            base_vacancy: definition.base_vacancy,
            base_cap_rate: definition.base_cap_rate,
            minimum_access: definition.minimum_access,
            minimum_utility_ratio: definition.minimum_utility_ratio,
            minimum_service_quality: definition.minimum_service_quality,
            complexity_factor: definition.complexity_factor,
            risk_weight: definition.risk_weight,
            conversion_suitability: if matches!(definition.zone, ZoneKind::Industrial) {
                0.45
            } else {
                0.7
            },
        }
    }

    /// Homes above shops and offices.
    const fn mixed(
        id: &'static str,
        definition: &'static Definition,
        [preferred_stories, max_stories]: [u32; 2],
        efficiency_ratio: f64,
        conversion_suitability: f64,
    ) -> Self {
        Self {
            conversion_suitability,
            ..Self::from_definition(
                id,
                definition,
                Use::Residential,
                &[Use::Residential, Use::Retail, Use::Office],
                ByUse::new(&[
                    (Use::Residential, 0.65),
                    (Use::Retail, 0.2),
                    (Use::Office, 0.15),
                ]),
                [preferred_stories, 3, max_stories],
                efficiency_ratio,
            )
        }
    }
}

/// By zone, and then by intensity. Mixed ones come last.
pub static DEFINITIONS: [Definition; 11] = [
    RESIDENTIAL_COTTAGE,
    RESIDENTIAL_ROWHOUSE,
    RESIDENTIAL_APARTMENT,
    COMMERCIAL_SHOP,
    COMMERCIAL_BLOCK,
    COMMERCIAL_OFFICE,
    INDUSTRIAL_WORKSHOP,
    INDUSTRIAL_WAREHOUSE,
    INDUSTRIAL_PLANT,
    MAIN_STREET_MIXED_USE,
    PODIUM_MIXED_USE,
];

pub static TYPOLOGIES: [Typology; 11] = [
    Typology::from_definition(
        "typology:residential_cottage",
        &DEFINITIONS[0],
        Use::Residential,
        &[Use::Residential],
        ByUse::new(&[(Use::Residential, 1.0)]),
        [2, 1, 2],
        0.86,
    ),
    Typology::from_definition(
        "typology:residential_rowhouse",
        &DEFINITIONS[1],
        Use::Residential,
        &[Use::Residential],
        ByUse::new(&[(Use::Residential, 1.0)]),
        [3, 2, 4],
        0.84,
    ),
    Typology::from_definition(
        "typology:residential_apartment",
        &DEFINITIONS[2],
        Use::Residential,
        &[Use::Residential],
        ByUse::new(&[(Use::Residential, 1.0)]),
        [8, 4, 14],
        0.8,
    ),
    Typology::from_definition(
        "typology:commercial_shop",
        &DEFINITIONS[3],
        Use::Retail,
        &[Use::Retail],
        ByUse::new(&[(Use::Retail, 1.0)]),
        [1, 1, 2],
        0.88,
    ),
    Typology::from_definition(
        "typology:commercial_block",
        &DEFINITIONS[4],
        Use::Office,
        &[Use::Retail, Use::Office],
        ByUse::new(&[(Use::Retail, 0.35), (Use::Office, 0.65)]),
        [4, 2, 8],
        0.82,
    ),
    Typology::from_definition(
        "typology:commercial_office",
        &DEFINITIONS[5],
        Use::Office,
        &[Use::Office],
        ByUse::new(&[(Use::Office, 1.0)]),
        [12, 6, 24],
        0.78,
    ),
    Typology::from_definition(
        "typology:industrial_workshop",
        &DEFINITIONS[6],
        Use::LightIndustrial,
        &[Use::LightIndustrial],
        ByUse::new(&[(Use::LightIndustrial, 1.0)]),
        [1, 1, 2],
        0.9,
    ),
    Typology::from_definition(
        "typology:industrial_warehouse",
        &DEFINITIONS[7],
        Use::Logistics,
        &[Use::Logistics, Use::LightIndustrial],
        ByUse::new(&[(Use::Logistics, 0.75), (Use::LightIndustrial, 0.25)]),
        [1, 1, 2],
        0.92,
    ),
    Typology::from_definition(
        "typology:industrial_plant",
        &DEFINITIONS[8],
        Use::HeavyIndustrial,
        &[Use::HeavyIndustrial],
        ByUse::new(&[(Use::HeavyIndustrial, 1.0)]),
        [2, 1, 4],
        0.88,
    ),
    Typology::mixed("main_street_mixed_use", &DEFINITIONS[9], [5, 8], 0.8, 0.82),
    Typology::mixed("podium_mixed_use", &DEFINITIONS[10], [12, 24], 0.76, 0.68),
];

const RESIDENTIAL_COTTAGE: Definition = Definition {
    id: "residential_cottage",
    zone: ZoneKind::Residential,
    intensity: Intensity::Low,
    construction_ticks: 50,
    resident_capacity: 10,
    job_capacity: 0,
    power_demand: 6.0,
    water_demand: 5.0,
    garbage_generation: 2.0,
    tax_base: 120.0,
    base_construction_cost: 35_000.0,
    soft_cost_ratio: 0.12,
    base_rent: 600.0,
    operating_expense_ratio: 0.28,
    base_vacancy: 0.08,
    base_cap_rate: 0.065,
    minimum_access: 0.25,
    minimum_utility_ratio: 0.45,
    minimum_service_quality: 0.25,
    complexity_factor: 1.0,
    risk_weight: 0.25,
};
const RESIDENTIAL_ROWHOUSE: Definition = Definition {
    id: "residential_rowhouse",
    zone: ZoneKind::Residential,
    intensity: Intensity::Medium,
    construction_ticks: 70,
    resident_capacity: 28,
    job_capacity: 0,
    power_demand: 16.0,
    water_demand: 14.0,
    garbage_generation: 5.0,
    tax_base: 250.0,
    base_construction_cost: 80_000.0,
    soft_cost_ratio: 0.14,
    base_rent: 480.0,
    operating_expense_ratio: 0.3,
    base_vacancy: 0.09,
    base_cap_rate: 0.06,
    minimum_access: 0.45,
    minimum_utility_ratio: 0.65,
    minimum_service_quality: 0.45,
    complexity_factor: 1.08,
    risk_weight: 0.35,
};
const RESIDENTIAL_APARTMENT: Definition = Definition {
    id: "residential_apartment",
    zone: ZoneKind::Residential,
    intensity: Intensity::High,
    construction_ticks: 100,
    resident_capacity: 72,
    job_capacity: 0,
    power_demand: 38.0,
    water_demand: 34.0,
    garbage_generation: 12.0,
    tax_base: 520.0,
    base_construction_cost: 170_000.0,
    soft_cost_ratio: 0.16,
    base_rent: 400.0,
    operating_expense_ratio: 0.33,
    base_vacancy: 0.1,
    base_cap_rate: 0.0575,
    minimum_access: 0.7,
    minimum_utility_ratio: 0.85,
    minimum_service_quality: 0.65,
    complexity_factor: 1.15,
    risk_weight: 0.5,
};
const COMMERCIAL_SHOP: Definition = Definition {
    id: "commercial_shop",
    zone: ZoneKind::Commercial,
    intensity: Intensity::Low,
    construction_ticks: 65,
    resident_capacity: 0,
    job_capacity: 8,
    power_demand: 12.0,
    water_demand: 7.0,
    garbage_generation: 4.0,
    tax_base: 220.0,
    base_construction_cost: 55_000.0,
    soft_cost_ratio: 0.12,
    base_rent: 1_400.0,
    operating_expense_ratio: 0.34,
    base_vacancy: 0.1,
    base_cap_rate: 0.07,
    minimum_access: 0.35,
    minimum_utility_ratio: 0.5,
    minimum_service_quality: 0.35,
    complexity_factor: 1.0,
    risk_weight: 0.3,
};
const COMMERCIAL_BLOCK: Definition = Definition {
    id: "commercial_block",
    zone: ZoneKind::Commercial,
    intensity: Intensity::Medium,
    construction_ticks: 85,
    resident_capacity: 0,
    job_capacity: 22,
    power_demand: 26.0,
    water_demand: 15.0,
    garbage_generation: 10.0,
    tax_base: 480.0,
    base_construction_cost: 125_000.0,
    soft_cost_ratio: 0.15,
    base_rent: 1_000.0,
    operating_expense_ratio: 0.36,
    base_vacancy: 0.11,
    base_cap_rate: 0.067,
    minimum_access: 0.55,
    minimum_utility_ratio: 0.7,
    minimum_service_quality: 0.5,
    complexity_factor: 1.1,
    risk_weight: 0.42,
};
const COMMERCIAL_OFFICE: Definition = Definition {
    id: "commercial_office",
    zone: ZoneKind::Commercial,
    intensity: Intensity::High,
    construction_ticks: 115,
    resident_capacity: 0,
    job_capacity: 45,
    power_demand: 45.0,
    water_demand: 25.0,
    garbage_generation: 16.0,
    tax_base: 900.0,
    base_construction_cost: 240_000.0,
    soft_cost_ratio: 0.18,
    base_rent: 900.0,
    operating_expense_ratio: 0.4,
    base_vacancy: 0.12,
    base_cap_rate: 0.065,
    minimum_access: 0.72,
    minimum_utility_ratio: 0.85,
    minimum_service_quality: 0.68,
    complexity_factor: 1.18,
    risk_weight: 0.58,
};
const MAIN_STREET_MIXED_USE: Definition = Definition {
    id: "main_street_mixed_use",
    zone: ZoneKind::Commercial,
    intensity: Intensity::Medium,
    construction_ticks: 85,
    resident_capacity: 32,
    job_capacity: 10,
    power_demand: 30.0,
    water_demand: 22.0,
    garbage_generation: 9.0,
    tax_base: 480.0,
    base_construction_cost: 125_000.0,
    soft_cost_ratio: 0.15,
    base_rent: 520.0,
    operating_expense_ratio: 0.32,
    base_vacancy: 0.09,
    base_cap_rate: 0.061,
    minimum_access: 0.5,
    minimum_utility_ratio: 0.7,
    minimum_service_quality: 0.45,
    complexity_factor: 1.1,
    risk_weight: 0.38,
};
const PODIUM_MIXED_USE: Definition = Definition {
    id: "podium_mixed_use",
    zone: ZoneKind::Commercial,
    intensity: Intensity::High,
    construction_ticks: 115,
    resident_capacity: 80,
    job_capacity: 24,
    power_demand: 60.0,
    water_demand: 50.0,
    garbage_generation: 20.0,
    tax_base: 950.0,
    base_construction_cost: 255_000.0,
    soft_cost_ratio: 0.17,
    base_rent: 450.0,
    operating_expense_ratio: 0.35,
    base_vacancy: 0.1,
    base_cap_rate: 0.059,
    minimum_access: 0.7,
    minimum_utility_ratio: 0.85,
    minimum_service_quality: 0.65,
    complexity_factor: 1.15,
    risk_weight: 0.52,
};
const INDUSTRIAL_WORKSHOP: Definition = Definition {
    id: "industrial_workshop",
    zone: ZoneKind::Industrial,
    intensity: Intensity::Low,
    construction_ticks: 80,
    resident_capacity: 0,
    job_capacity: 14,
    power_demand: 22.0,
    water_demand: 12.0,
    garbage_generation: 8.0,
    tax_base: 320.0,
    base_construction_cost: 85_000.0,
    soft_cost_ratio: 0.11,
    base_rent: 1_250.0,
    operating_expense_ratio: 0.32,
    base_vacancy: 0.09,
    base_cap_rate: 0.078,
    minimum_access: 0.3,
    minimum_utility_ratio: 0.55,
    minimum_service_quality: 0.2,
    complexity_factor: 1.0,
    risk_weight: 0.32,
};
const INDUSTRIAL_WAREHOUSE: Definition = Definition {
    id: "industrial_warehouse",
    zone: ZoneKind::Industrial,
    intensity: Intensity::Medium,
    construction_ticks: 100,
    resident_capacity: 0,
    job_capacity: 32,
    power_demand: 45.0,
    water_demand: 22.0,
    garbage_generation: 16.0,
    tax_base: 650.0,
    base_construction_cost: 175_000.0,
    soft_cost_ratio: 0.13,
    base_rent: 1_050.0,
    operating_expense_ratio: 0.3,
    base_vacancy: 0.1,
    base_cap_rate: 0.075,
    minimum_access: 0.55,
    minimum_utility_ratio: 0.7,
    minimum_service_quality: 0.25,
    complexity_factor: 1.08,
    risk_weight: 0.42,
};
const INDUSTRIAL_PLANT: Definition = Definition {
    id: "industrial_plant",
    zone: ZoneKind::Industrial,
    intensity: Intensity::High,
    construction_ticks: 130,
    resident_capacity: 0,
    job_capacity: 70,
    power_demand: 90.0,
    water_demand: 50.0,
    garbage_generation: 32.0,
    tax_base: 1_300.0,
    base_construction_cost: 320_000.0,
    soft_cost_ratio: 0.15,
    base_rent: 950.0,
    operating_expense_ratio: 0.34,
    base_vacancy: 0.12,
    base_cap_rate: 0.072,
    minimum_access: 0.75,
    minimum_utility_ratio: 0.88,
    minimum_service_quality: 0.3,
    complexity_factor: 1.18,
    risk_weight: 0.6,
};
