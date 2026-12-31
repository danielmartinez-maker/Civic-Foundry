//! Lines of business.

use prism_domain::economy::{FirmKind, Sector};
use prism_domain::mods::SectorFile;
use serde::Serialize;

use crate::definitions::Definitions;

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

#[derive(Clone, Copy, Debug, PartialEq)]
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

impl Profile {
    pub fn of(sector: Sector) -> &'static Self {
        let mut all = Definitions::stock().sectors().iter();
        all.find(|it| it.sector == sector)
            .expect("every sector has a profile")
    }

    pub(crate) fn of_file(file: &SectorFile) -> Self {
        Self {
            sector: file.id,
            kind: file.kind,
            skills: file.skills,
            price_multiplier: file.price_multiplier,
            wage_multiplier: file.wage_multiplier,
            rent_per_job: file.rent_per_job,
            capex_per_job: file.capex_per_job,
            energy_intensity: file.energy_intensity,
        }
    }

    /// The sectors that a firm of this kind can be in, in the order in which it looks at
    /// them.
    pub fn open_to(kind: FirmKind) -> impl Iterator<Item = &'static Self> {
        let all = Definitions::stock().sectors().iter();
        all.filter(move |profile| profile.kind == kind)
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
