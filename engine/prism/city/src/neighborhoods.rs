//! How good services make a neighborhood, from `NeighborhoodQualitySystem.ts`.

use prism_world::js_math::clamp01;
use serde::{Deserialize, Serialize};

use crate::coverage::Access;
use crate::service_demand::Site;
use crate::services::Department;
use crate::zones::ZoneKind;

/// This much waste at a building is as bad as it gets.
const MOST_WASTE: f64 = 24.0;
/// Nothing is an issue from here on.
const GOOD: f64 = 0.85;

/// How well recent calls of each kind went, from 0 to 1.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct CallOutcomes {
    pub fire: f64,
    pub police: f64,
    pub healthcare: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Issue {
    None,
    Fire,
    Police,
    Healthcare,
    Education,
    Garbage,
}

impl From<Department> for Issue {
    fn from(department: Department) -> Self {
        match department {
            Department::Fire => Self::Fire,
            Department::Police => Self::Police,
            Department::Healthcare => Self::Healthcare,
            Department::Education => Self::Education,
            Department::Garbage => Self::Garbage,
        }
    }
}

/// All values go from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    pub fire_safety: f64,
    pub police_safety: f64,
    pub healthcare_access: f64,
    pub education_access: f64,
    pub garbage_cleanliness: f64,
    #[serde(rename = "combinedServiceQuality")]
    pub combined: f64,
    pub primary_issue: Issue,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Neighborhoods {
    /// In the order of the sites.
    pub buildings: Vec<Quality>,
    #[serde(rename = "citywideServiceQuality")]
    pub homes: f64,
    #[serde(rename = "commercialServiceQuality")]
    pub shops: f64,
}

/// `access` belongs to the sites, and `waste` tells what waits at a cell,
/// never less than nothing.
pub fn neighborhoods(
    sites: &[Site],
    access: &[Access],
    outcomes: &CallOutcomes,
    waste: impl Fn(usize) -> f64,
) -> Neighborhoods {
    let buildings: Vec<_> = sites
        .iter()
        .zip(access)
        .map(|(site, access)| quality(access, outcomes, waste(site.cell)))
        .collect();
    let in_zone = |zone| {
        let pairs = sites.iter().zip(&buildings);
        pairs.filter_map(move |(site, quality)| (site.definition.zone == zone).then_some(quality))
    };
    let all = average(buildings.iter().map(|quality| quality.combined)).unwrap_or(1.0);
    let homes = in_zone(ZoneKind::Residential).map(|quality| quality.combined);
    let shops = in_zone(ZoneKind::Commercial)
        .map(|quality| (quality.police_safety + quality.garbage_cleanliness) / 2.0);
    Neighborhoods {
        homes: average(homes).unwrap_or(all),
        shops: average(shops).unwrap_or(all),
        buildings,
    }
}

fn quality(access: &Access, outcomes: &CallOutcomes, waste: f64) -> Quality {
    let safety = |access: f64, outcome| clamp01(access * 0.75 + clamp01(outcome) * 0.25);
    let fire = safety(access.fire, outcomes.fire);
    let police = safety(access.police, outcomes.police);
    let healthcare = safety(access.healthcare, outcomes.healthcare);
    let education = clamp01(access.education);
    let tidiness = clamp01(1.0 - waste / MOST_WASTE);
    let garbage = clamp01(access.garbage * 0.65 + tidiness * 0.35);

    // In the order of the names, so that the first of equal ones is taken.
    let mut worst = (Department::Education, education);
    for part in [
        (Department::Fire, fire),
        (Department::Garbage, garbage),
        (Department::Healthcare, healthcare),
        (Department::Police, police),
    ] {
        if part.1 < worst.1 {
            worst = part;
        }
    }
    Quality {
        fire_safety: fire,
        police_safety: police,
        healthcare_access: healthcare,
        education_access: education,
        garbage_cleanliness: garbage,
        combined: 0.22 * fire
            + 0.22 * police
            + 0.22 * healthcare
            + 0.20 * education
            + 0.14 * garbage,
        primary_issue: if worst.1 >= GOOD {
            Issue::None
        } else {
            worst.0.into()
        },
    }
}

fn average(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (count, sum) = values.fold((0_u32, 0.0), |(count, sum), value| (count + 1, sum + value));
    (count > 0).then(|| sum / f64::from(count))
}
