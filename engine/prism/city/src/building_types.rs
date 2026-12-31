//! What a kind of building is. `definitions.rs` has which there are.

use prism_domain::buildings::Use;
use prism_domain::mods::{BuildingFile, Size, UseShare};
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
    #[serde(skip)]
    pub name: &'static str,
    /// How it stands on its parcel.
    #[serde(skip)]
    pub typology: &'static Typology,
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
    pub fn reference_area(&self) -> f64 {
        reference_area(self.resident_capacity, self.job_capacity)
    }

    /// Names and lists stay in memory, as buildings refer to them for as long as they stand.
    pub(crate) fn of_file(file: &BuildingFile) -> Self {
        Self {
            id: file.id.clone().leak(),
            name: file.name.clone().leak(),
            typology: Box::leak(Box::new(Typology::of_file(file))),
            zone: file.zone.into(),
            intensity: match file.intensity {
                Size::Low => Intensity::Low,
                Size::Medium => Intensity::Medium,
                Size::High => Intensity::High,
            },
            construction_ticks: file.construction_ticks,
            resident_capacity: file.resident_capacity,
            job_capacity: file.job_capacity,
            power_demand: file.power_demand,
            water_demand: file.water_demand,
            garbage_generation: file.garbage_generation,
            tax_base: file.tax_base,
            base_construction_cost: file.base_construction_cost,
            soft_cost_ratio: file.soft_cost_ratio,
            base_rent: file.base_rent,
            operating_expense_ratio: file.operating_expense_ratio,
            base_vacancy: file.base_vacancy,
            base_cap_rate: file.base_cap_rate,
            minimum_access: file.minimum_access,
            minimum_utility_ratio: file.minimum_utility_ratio,
            minimum_service_quality: file.minimum_service_quality,
            complexity_factor: file.complexity_factor,
            risk_weight: file.risk_weight,
        }
    }
}

/// A building as it stands on its parcel.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Typology {
    pub id: &'static str,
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
    /// What a square meter earns in a year if nothing is vacant.
    #[serde(skip)]
    pub rent_per_m2: f64,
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
    /// How a kind of building usually stands.
    fn of_file(file: &BuildingFile) -> Self {
        let area = reference_area(file.resident_capacity, file.job_capacity);
        // The first of the largest shares.
        let largest = file
            .uses
            .iter()
            .fold(None, |largest: Option<&UseShare>, it| {
                largest.filter(|known| known.share >= it.share).or(Some(it))
            });
        let primary_use = largest.map_or(Use::Civic, |it| it.kind);
        let mut jobs_per_1000_m2 = ByUse::new(&USUAL_JOBS_PER_1000_M2);
        if file.job_capacity > 0 && primary_use != Use::Residential {
            let jobs = f64::from(file.job_capacity) / area * 1_000.0;
            jobs_per_1000_m2.set(primary_use, jobs);
        }
        let mut default_use_mix = ByUse::default();
        for it in &file.uses {
            default_use_mix.set(it.kind, it.share);
        }
        let is_mixed = file.resident_capacity > 0 && file.job_capacity > 0;
        let id = if is_mixed {
            file.id.clone()
        } else {
            format!("typology:{}", file.id)
        };
        let cost_per_m2 = file.base_construction_cost / area;
        let measured = file.base_construction_cost / cost_per_m2;
        let capacity = f64::from(file.resident_capacity + file.job_capacity);
        let maintenance = file.base_construction_cost * 0.018 / area;
        let allowed_uses: Vec<_> = file.uses.iter().map(|it| it.kind).collect();
        Self {
            id: id.leak(),
            primary_use,
            allowed_uses: allowed_uses.leak(),
            default_use_mix,
            preferred_stories: file.stories.usual,
            min_stories: file.stories.least,
            max_stories: file.stories.most,
            floor_height_meters: if file.stories.usual >= 8 { 3.4 } else { 3.2 },
            efficiency_ratio: file.efficiency_ratio,
            cost_per_m2,
            rent_per_m2: file.base_rent * capacity / measured,
            maintenance_cost_per_m2: if maintenance > 1.0 { maintenance } else { 1.0 },
            construction_ticks_per_1000_m2: f64::from(file.construction_ticks) / area * 1_000.0,
            residential_unit_area_m2: 82.0,
            jobs_per_1000_m2,
            power_demand_per_1000_m2: file.power_demand / area * 1_000.0,
            water_demand_per_1000_m2: file.water_demand / area * 1_000.0,
            garbage_per_1000_m2: file.garbage_generation / area * 1_000.0,
            tax_base_per_m2: file.tax_base / area,
            base_rent_per_m2: file.base_rent / area,
            operating_expense_ratio: file.operating_expense_ratio,
            base_vacancy: file.base_vacancy,
            base_cap_rate: file.base_cap_rate,
            minimum_access: file.minimum_access,
            minimum_utility_ratio: file.minimum_utility_ratio,
            minimum_service_quality: file.minimum_service_quality,
            complexity_factor: file.complexity_factor,
            risk_weight: file.risk_weight,
            conversion_suitability: file.conversion_suitability,
        }
    }
}

const USUAL_JOBS_PER_1000_M2: [(Use, f64); 7] = [
    (Use::Retail, 28.0),
    (Use::Office, 45.0),
    (Use::Hospitality, 22.0),
    (Use::LightIndustrial, 18.0),
    (Use::HeavyIndustrial, 12.0),
    (Use::Logistics, 9.0),
    (Use::Civic, 25.0),
];

fn reference_area(residents: u32, jobs: u32) -> f64 {
    f64::from(u32::max(residents * 32 + jobs * 28, 120))
}
