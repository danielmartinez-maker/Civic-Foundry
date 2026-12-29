//! Lines of business.

use prism_domain::economy::{FirmKind, Sector};
use serde::Serialize;

/// Skills from low to high.
pub const SKILLS: usize = 3;

/// Which kind of work a sector is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occupation {
    Sales,
    Production,
    Logistics,
    Professional,
}

/// How many work in each occupation. Only the city has jobs in care and education.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Occupations {
    pub sales_service: u64,
    pub production: u64,
    pub logistics: u64,
    pub professional: u64,
    pub care_education: u64,
}

impl Occupations {
    pub fn add(&mut self, occupation: Occupation, workers: u64) {
        *match occupation {
            Occupation::Sales => &mut self.sales_service,
            Occupation::Production => &mut self.production,
            Occupation::Logistics => &mut self.logistics,
            Occupation::Professional => &mut self.professional,
        } += workers;
    }
}

#[derive(Debug)]
pub struct Profile {
    pub sector: Sector,
    pub kind: FirmKind,
    /// Share of jobs that need each skill.
    pub skills: [f64; SKILLS],
    pub price_multiplier: f64,
    pub wage_multiplier: f64,
    pub rent_per_job: f64,
    pub capex_per_job: f64,
    pub energy_intensity: f64,
}

const fn profile(sector: Sector, kind: FirmKind, skills: [f64; 3], costs: [f64; 5]) -> Profile {
    let [
        price_multiplier,
        wage_multiplier,
        rent_per_job,
        capex_per_job,
        energy_intensity,
    ] = costs;
    Profile {
        sector,
        kind,
        skills,
        price_multiplier,
        wage_multiplier,
        rent_per_job,
        capex_per_job,
        energy_intensity,
    }
}

/// In the order in which a firm looks at them.
const PROFILES: [Profile; 10] = [
    profile(
        Sector::FoodProcessing,
        FirmKind::LightManufacturing,
        [0.55, 0.35, 0.1],
        [0.95, 0.9, 0.08, 0.06, 1.3],
    ),
    profile(
        Sector::ConstructionMaterials,
        FirmKind::LightManufacturing,
        [0.5, 0.4, 0.1],
        [1.05, 1.0, 0.07, 0.09, 1.6],
    ),
    profile(
        Sector::SteelMetals,
        FirmKind::AssemblyManufacturing,
        [0.4, 0.45, 0.15],
        [1.1, 1.1, 0.08, 0.14, 2.2],
    ),
    profile(
        Sector::Machinery,
        FirmKind::AssemblyManufacturing,
        [0.25, 0.5, 0.25],
        [1.25, 1.25, 0.09, 0.12, 1.2],
    ),
    profile(
        Sector::Automotive,
        FirmKind::AssemblyManufacturing,
        [0.3, 0.45, 0.25],
        [1.35, 1.3, 0.1, 0.16, 1.4],
    ),
    profile(
        Sector::LogisticsWarehousing,
        FirmKind::WholesaleLogistics,
        [0.6, 0.3, 0.1],
        [0.95, 0.9, 0.12, 0.07, 1.1],
    ),
    profile(
        Sector::Wholesale,
        FirmKind::WholesaleLogistics,
        [0.4, 0.45, 0.15],
        [1.0, 1.0, 0.1, 0.04, 0.8],
    ),
    profile(
        Sector::Retail,
        FirmKind::RetailLocal,
        [0.65, 0.3, 0.05],
        [1.0, 0.85, 0.14, 0.03, 0.7],
    ),
    profile(
        Sector::Hospitality,
        FirmKind::RetailLocal,
        [0.7, 0.25, 0.05],
        [1.15, 0.85, 0.15, 0.04, 1.0],
    ),
    profile(
        Sector::ProfessionalServices,
        FirmKind::Office,
        [0.1, 0.35, 0.55],
        [1.0, 1.5, 0.16, 0.04, 0.8],
    ),
];

impl Profile {
    pub fn of(sector: Sector) -> &'static Self {
        let index = PROFILES.iter().position(|it| it.sector == sector);
        &PROFILES[index.expect("every sector has a profile")]
    }

    /// The sectors that a firm of this kind can be in.
    pub fn open_to(kind: FirmKind) -> impl Iterator<Item = &'static Self> {
        PROFILES.iter().filter(move |profile| profile.kind == kind)
    }

    pub fn occupation(&self) -> Occupation {
        match self.kind {
            FirmKind::RetailLocal => Occupation::Sales,
            FirmKind::WholesaleLogistics => Occupation::Logistics,
            FirmKind::Office => Occupation::Professional,
            FirmKind::LightManufacturing | FirmKind::AssemblyManufacturing => {
                Occupation::Production
            }
        }
    }
}
