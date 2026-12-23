//! Homes that make way for larger ones, from `RedevelopmentPressureSystem.ts` and
//! `RedevelopmentExecutionSystem.ts`.

use std::cmp::Ordering;

use prism_domain::cadastre::id_order::compare_ids;
use prism_domain::compat::city_save::SavedPolicy;
use prism_world::js_math::clamp;
use serde::Serialize;

use crate::building_types::Definition;
use crate::projects::Project;

/// Share of its construction cost that tearing down a building costs.
const DEMOLITION: f64 = 0.08;
const MOVING_COST_PER_RESIDENT: f64 = 250.0;
/// Below this, a building stays.
const LEAST_PRESSURE: f64 = 0.25;

/// A residential building, and what could stand there instead.
#[derive(Clone, Debug, PartialEq)]
pub struct Home {
    pub cell: usize,
    /// The name of its lot.
    pub lot_id: String,
    pub definition: &'static Definition,
    pub residents: f64,
    pub lower_income_residents: f64,
    /// How affordable its homes are, from 0 to 1.
    pub affordability: f64,
    /// Whether its developer still has money in it.
    pub has_stake: bool,
    /// What the building that stands there would cost and earn now.
    pub now: Project,
    /// Only larger ones.
    pub options: Vec<Project>,
}

/// How much more than now the best replacement is worth.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pressure {
    pub lot_id: String,
    #[serde(rename = "bestReplacementDefinitionId")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub best: Option<&'static str>,
    pub current_use_value: f64,
    pub demolition_cost: f64,
    pub displacement_cost: f64,
    pub net_redevelopment_value: f64,
    /// As a share of what the building is worth now.
    pub pressure: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Admitted,
    LowPressure,
    UnplacedResidents,
    ActiveCommitment,
    PhysicalCapacity,
    AffordableCapacity,
    LowerIncomeRelocation,
    RedevelopmentEconomics,
}

/// Who needs a home in the city, and for how many there is room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HousingStock {
    pub population: f64,
    pub capacity: f64,
    /// Room in homes that people can afford.
    pub affordable_capacity: f64,
    pub homeless: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Redevelopment {
    /// By the pressure on them.
    pub parcels: Vec<Pressure>,
    pub high_pressure_count: usize,
    pub average_pressure: f64,
    /// Lots with something better to build, and whether that can happen.
    pub decisions: Vec<(String, Verdict)>,
    /// By cell, with the name of the lot.
    #[serde(skip)]
    pub projects: Vec<(usize, String, Project)>,
    pub remaining_physical_capacity: f64,
    pub remaining_effective_affordable_capacity: f64,
}

/// `spare_homes` tells for how many people with little money there is room outside the
/// building at a cell.
pub fn plan(
    homes: &[Home],
    stock: &HousingStock,
    policy: &SavedPolicy,
    spare_homes: impl Fn(usize) -> f64,
) -> Redevelopment {
    let mut ranked: Vec<_> = homes.iter().map(|home| (pressure_on(home), home)).collect();
    ranked.sort_by(|((a, _), _), ((b, _), _)| {
        by_size(b.pressure, a.pressure).then_with(|| compare_ids(&a.lot_id, &b.lot_id))
    });
    let sum = ranked
        .iter()
        .fold(0.0, |sum, ((it, _), _)| sum + it.pressure);
    let mut plan = Redevelopment {
        high_pressure_count: ranked
            .iter()
            .filter(|((it, _), _)| it.pressure >= LEAST_PRESSURE)
            .count(),
        average_pressure: if ranked.is_empty() {
            0.0
        } else {
            sum / ranked.len() as f64
        },
        parcels: Vec::new(),
        decisions: Vec::new(),
        projects: Vec::new(),
        remaining_physical_capacity: stock.capacity,
        remaining_effective_affordable_capacity: stock.affordable_capacity,
    };
    // Spare homes that people from the buildings before will need.
    let mut reserved = 0.0;
    for ((pressure, best), home) in &ranked {
        let Some(best) = best else { continue };
        let capacity = f64::from(home.definition.resident_capacity);
        let physical = plan.remaining_physical_capacity - capacity;
        let affordable =
            plan.remaining_effective_affordable_capacity - capacity * home.affordability;
        let needed = home.lower_income_residents * policy.lower_income_relocation_protection;
        let has_spare_homes = || {
            home.lower_income_residents <= 0.0
                || f64::max(0.0, spare_homes(home.cell) - reserved) >= needed
        };
        let project = best.after(pressure.demolition_cost + pressure.displacement_cost);
        let verdict = if stock.homeless > 0.0 {
            Verdict::UnplacedResidents
        } else if pressure.pressure < LEAST_PRESSURE {
            Verdict::LowPressure
        } else if home.has_stake {
            Verdict::ActiveCommitment
        } else if physical < stock.population {
            Verdict::PhysicalCapacity
        } else if affordable < stock.population * policy.redevelopment_affordable_floor {
            Verdict::AffordableCapacity
        } else if !has_spare_homes() {
            Verdict::LowerIncomeRelocation
        } else if !project.feasible {
            Verdict::RedevelopmentEconomics
        } else {
            Verdict::Admitted
        };
        plan.decisions.push((home.lot_id.clone(), verdict));
        if verdict == Verdict::Admitted {
            plan.projects
                .push((home.cell, home.lot_id.clone(), project));
            plan.remaining_physical_capacity = physical;
            plan.remaining_effective_affordable_capacity = affordable;
            reserved += needed;
        }
    }
    plan.parcels = ranked.into_iter().map(|((it, _), _)| it).collect();
    plan
}

fn pressure_on(home: &Home) -> (Pressure, Option<&Project>) {
    let current_use_value = f64::max(1.0, home.now.stabilized_value);
    let demolition_cost = home.definition.base_construction_cost * DEMOLITION;
    let displacement_cost = home.residents * MOVING_COST_PER_RESIDENT;
    let feasible = home.options.iter().filter(|option| option.feasible);
    let gains = feasible.map(|option| {
        let costs = f64::max(0.0, option.total_development_cost - option.land_value);
        let gain = option.stabilized_value
            - costs
            - current_use_value
            - demolition_cost
            - displacement_cost;
        (clamp(gain / current_use_value, 0.0, 1.25), gain, option)
    });
    let best = gains.min_by(|(a, gain_a, option_a), (b, gain_b, option_b)| {
        by_size(*b, *a)
            .then(by_size(*gain_b, *gain_a))
            .then_with(|| compare_ids(option_a.definition.id, option_b.definition.id))
    });
    let pressure = Pressure {
        lot_id: home.lot_id.clone(),
        best: best.map(|(_, _, option)| option.definition.id),
        current_use_value,
        demolition_cost,
        displacement_cost,
        net_redevelopment_value: best.map_or(0.0, |(_, gain, _)| gain),
        pressure: best.map_or(0.0, |(pressure, _, _)| pressure),
    };
    (pressure, best.map(|(_, _, option)| option))
}

fn by_size(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}
