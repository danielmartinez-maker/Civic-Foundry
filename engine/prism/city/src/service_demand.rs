//! What buildings need.

use prism_domain::compat::city_save::SavedNeeds;
use prism_world::js_math::clamp01;
use serde::{Deserialize, Serialize};

use crate::air::ILLNESS;
use crate::building_types::Definition;
use crate::coverage::Access;
use crate::ecs::Workers;
use crate::services::Department;
use crate::zones::ZoneKind;

/// A building in use. Lists of these are in the order of the buildings' names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub cell: usize,
    pub definition: &'static Definition,
    pub completion_tick: u64,
}

/// What happens at a building in other systems.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Situation {
    #[serde(default)]
    pub residents: Residents,
    pub elementary_pupils: f64,
    /// Share of the water it needs that arrives.
    pub water: f64,
    /// Waste that waits for collection.
    pub waste: f64,
    /// How severe the open incidents of each kind are, added up.
    #[serde(default)]
    pub unresolved: Unresolved,
    /// How much people there suffer in a heat wave, from 0 to 1.
    #[serde(default)]
    pub heat: f64,
    /// The share of people there who have the flu.
    #[serde(default)]
    pub sick: f64,
    /// How much harm the air does, from 0 to 1.
    pub bad_air: f64,
}

/// The people who live in a building.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Residents {
    pub count: f64,
    /// How much care they need together, in healthy young people who need as much.
    pub frailty: f64,
    /// The share of those who can work that have no job, from 0 to 1.
    pub unemployment: f64,
}

/// How much more care someone needs than a healthy young person, by their health from 0 to 100.
pub(crate) fn frailty(health: u8) -> f64 {
    0.6 + (100.0 - f64::from(health.min(100))) / 20.0
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Unresolved {
    pub fire: f64,
    pub police: f64,
    pub healthcare: f64,
}

/// The workers of the whole city.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct People {
    pub workforce: f64,
    pub unemployed: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Needs {
    pub fire: f64,
    pub police: f64,
    pub healthcare: f64,
    #[serde(rename = "educationStudents")]
    pub pupils: f64,
    pub garbage: f64,
}

impl Needs {
    pub fn of(&self, department: Department) -> f64 {
        match department {
            Department::Fire => self.fire,
            Department::Police => self.police,
            Department::Healthcare => self.healthcare,
            Department::Education => self.pupils,
            Department::Garbage => self.garbage,
        }
    }
}

impl From<SavedNeeds> for Needs {
    fn from(saved: SavedNeeds) -> Self {
        Self {
            fire: saved.fire,
            police: saved.police,
            healthcare: saved.healthcare,
            pupils: saved.education_students,
            garbage: saved.garbage,
        }
    }
}

impl From<Needs> for SavedNeeds {
    fn from(needs: Needs) -> Self {
        Self {
            fire: needs.fire,
            police: needs.police,
            healthcare: needs.healthcare,
            education_students: needs.pupils,
            garbage: needs.garbage,
        }
    }
}

/// How full a building is, from 0 to 1.
fn occupancy(site: &Site, residents: f64) -> f64 {
    clamp01(residents / f64::from(site.definition.resident_capacity.max(1)))
}

pub(crate) fn homes(sites: &[Site]) -> impl Iterator<Item = &Site> {
    sites.iter().filter(|site| site.definition.has_homes())
}

/// How far a building is out of reach of a department, as last measured. New ones
/// count as reached.
fn gap(access: Option<&Access>, department: Department) -> f64 {
    1.0 - access.map_or(1.0, |access| clamp01(access.of(department)))
}

/// What a heat wave adds to the care that a resident needs, at worst.
const HEAT_ILLNESS: f64 = 0.05;

/// The care that a resident with flu needs besides.
const FLU_CARE: f64 = 0.1;

/// What each site needs. `at` tells what happens there, and `access` how well
/// services reached it before.
pub fn needs<'a>(
    cores: &Workers,
    sites: &[Site],
    people: &People,
    at: impl Fn(usize) -> Situation + Sync,
    access: impl Fn(usize) -> Option<&'a Access> + Sync,
) -> Vec<Needs> {
    let unemployment = if people.workforce <= 0.0 {
        0.0
    } else {
        clamp01(people.unemployed / people.workforce)
    };
    let needs = |site: &Site| {
        let Situation {
            residents,
            elementary_pupils,
            water,
            waste,
            unresolved,
            heat,
            sick,
            bad_air,
        } = at(site.cell);
        let access = access(site.cell);
        // Thieves come to shops and factories from the whole city.
        let unemployment = if site.definition.zone == ZoneKind::Residential {
            clamp01(residents.unemployment)
        } else {
            unemployment
        };
        let (fire, industry_fire, police) = match site.definition.zone {
            ZoneKind::Residential => (0.08, 0.0, 0.0),
            ZoneKind::Commercial => (0.12, 0.0, 0.16),
            ZoneKind::Industrial => (0.22, 0.12, 0.04),
        };
        Needs {
            fire: fire
                + occupancy(site, residents.count) * 0.08
                + industry_fire
                + f64::max(0.0, unresolved.fire) * 0.05
                + gap(access, Department::Fire) * 0.08,
            police: residents.count * 0.012
                + police
                + unemployment * 0.08
                + f64::max(0.0, unresolved.police) * 0.05
                + gap(access, Department::Police) * 0.05,
            healthcare: residents.frailty * 0.01
                + residents.count * (HEAT_ILLNESS * heat + FLU_CARE * sick + ILLNESS * bad_air)
                + (1.0 - clamp01(water)) * 0.16
                + f64::max(0.0, waste) * 0.015
                + f64::max(0.0, unresolved.healthcare) * 0.05
                + gap(access, Department::Healthcare) * 0.05,
            pupils: if site.definition.has_homes() {
                elementary_pupils
            } else {
                0.0
            },
            garbage: site.definition.garbage_generation,
        }
    };
    cores.each(sites, needs)
}

/// Ticks in a year of the calendar that people age by.
const YEAR: f64 = 600.0;
/// Older buildings burn no more easily.
const OLDEST: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    Low,
    Moderate,
    High,
}

/// In the order of the game's names for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FireCause {
    BuildingAge,
    FireAccessGap,
    Occupancy,
    UnresolvedFireHistory,
    ZoneUse,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FireFactor {
    pub name: FireCause,
    pub contribution: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FireRisk {
    /// From 0 to 1.
    pub score: f64,
    pub band: Risk,
    pub age_years: f64,
    /// They add up to the score. The worst comes first.
    pub factors: [FireFactor; 5],
}

/// How likely each site is to burn. `residents` tells how many live in a cell, and
/// `unresolved` and `access` are as in `needs`.
pub fn fire_risks<'a>(
    sites: &[Site],
    residents: impl Fn(usize) -> f64,
    tick: u64,
    unresolved_fire: impl Fn(usize) -> f64,
    access: impl Fn(usize) -> Option<&'a Access>,
) -> Vec<FireRisk> {
    let risk = |site: &Site| {
        let age_years = tick.saturating_sub(site.completion_tick) as f64 / YEAR;
        let zone = match site.definition.zone {
            ZoneKind::Residential => 0.15,
            ZoneKind::Commercial => 0.35,
            ZoneKind::Industrial => 0.55,
        };
        let zone_use = clamp01(zone * 0.6 + site.definition.risk_weight * 0.7);
        let mut factors = [
            (FireCause::ZoneUse, 0.35 * zone_use),
            (
                FireCause::Occupancy,
                0.2 * occupancy(site, residents(site.cell)),
            ),
            (
                FireCause::BuildingAge,
                0.2 * f64::min(1.0, age_years / OLDEST),
            ),
            (
                FireCause::UnresolvedFireHistory,
                0.15 * clamp01(unresolved_fire(site.cell)),
            ),
            (
                FireCause::FireAccessGap,
                0.1 * gap(access(site.cell), Department::Fire),
            ),
        ]
        .map(|(name, contribution)| FireFactor { name, contribution });
        factors.sort_by(|a, b| {
            let worst_first = b.contribution.total_cmp(&a.contribution);
            worst_first.then_with(|| a.name.cmp(&b.name))
        });
        let score = factors
            .iter()
            .fold(0.0, |sum, factor| sum + factor.contribution);
        let score = clamp01(score);
        FireRisk {
            score,
            band: match score {
                0.55.. => Risk::High,
                0.3.. => Risk::Moderate,
                _ => Risk::Low,
            },
            age_years,
            factors,
        }
    };
    sites.iter().map(risk).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn homes_with(residents: Residents) -> Needs {
        let definition = crate::definitions::Definitions::stock()
            .buildings()
            .iter()
            .find(|it| it.resident_capacity > 0)
            .unwrap();
        let site = Site {
            cell: 3,
            definition,
            completion_tick: 0,
        };
        let people = People {
            workforce: 10.0,
            unemployed: 1.0,
        };
        let at = |_| Situation {
            residents,
            water: 1.0,
            ..Situation::default()
        };
        needs(&Workers::default(), &[site], &people, at, |_| None)[0]
    }

    #[test]
    fn who_lives_in_a_building_decides_what_it_needs() {
        let healthy = Residents {
            count: 4.0,
            frailty: 4.0 * frailty(92),
            unemployment: 0.0,
        };
        let usual = homes_with(healthy);
        let old = homes_with(Residents {
            frailty: 4.0 * frailty(55),
            ..healthy
        });
        assert!((usual.healthcare - 0.04).abs() < 1e-9);
        assert!(old.healthcare > 2.0 * usual.healthcare);
        assert_eq!((old.fire, old.police), (usual.fire, usual.police));
        let without_work = homes_with(Residents {
            unemployment: 1.0,
            ..healthy
        });
        assert!(without_work.police > 2.0 * usual.police);
        assert_eq!(without_work.healthcare, usual.healthcare);
        let empty = homes_with(Residents::default());
        assert!(empty.fire < usual.fire && empty.healthcare == 0.0 && empty.police == 0.0);
    }
}
