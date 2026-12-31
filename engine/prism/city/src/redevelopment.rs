//! Homes that make way for larger ones.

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
    /// Nobody may replace it.
    pub is_protected: bool,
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
    Protected,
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
        let verdict = if home.is_protected {
            Verdict::Protected
        } else if stock.homeless > 0.0 {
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

#[cfg(test)]
mod tests {
    use super::*;

    const POLICY: SavedPolicy = SavedPolicy {
        density_bonus: 0.0,
        affordable_housing_share: 0.0,
        development_fee_rate: 0.0,
        permitting_cost_reduction: 0.0,
        redevelopment_affordable_floor: 0.0,
        lower_income_relocation_protection: 0.5,
    };
    const STOCK: HousingStock = HousingStock {
        population: 100.0,
        capacity: 1000.0,
        affordable_capacity: 1000.0,
        homeless: 0.0,
    };

    fn project(id: &str, stabilized_value: f64) -> Project {
        Project {
            definition: crate::definitions::Definitions::stock()
                .building(id)
                .unwrap(),
            construction_ticks: 10,
            legal: true,
            feasible: true,
            land_value: 10_000.0,
            access_score: 1.0,
            achievable_rent: 1.0,
            rentable_capacity: 1.0,
            gross_potential_rent: 1.0,
            vacancy_rate: 0.0,
            effective_gross_income: 1.0,
            operating_expenses: 0.0,
            property_taxes: 0.0,
            net_operating_income: 1.0,
            hard_construction_cost: 0.0,
            soft_costs: 0.0,
            site_preparation_cost: 0.0,
            pre_finance_development_cost: 110_000.0,
            market_financing_cost: 0.0,
            total_development_cost: 110_000.0,
            cap_rate: 0.05,
            stabilized_value,
            yield_on_cost: 0.0,
            return_on_cost: 0.0,
            residual_land_value: 1e9,
            risk_score: 0.0,
            obstacles: Vec::new(),
        }
    }

    /// A small home that is worth 100,000. Something larger would be worth `gain` more than
    /// that and all it costs: building it, tearing this down and moving ten residents.
    fn home(gain: f64) -> Home {
        let definition = crate::definitions::Definitions::stock()
            .buildings()
            .iter()
            .filter(|it| it.resident_capacity > 0)
            .min_by_key(|it| it.resident_capacity)
            .unwrap();
        let friction = definition.base_construction_cost * 0.08 + 10.0 * 250.0;
        let worth = 200_000.0 + friction + gain;
        Home {
            cell: 0,
            lot_id: String::from("lot:0,0"),
            definition,
            residents: 10.0,
            lower_income_residents: 4.0,
            affordability: 1.0,
            has_stake: false,
            is_protected: false,
            now: project(definition.id, 100_000.0),
            options: vec![project(definition.id, worth)],
        }
    }

    fn verdict(home: Home, stock: &HousingStock, spare_homes: f64) -> Verdict {
        plan(&[home], stock, &POLICY, |_| spare_homes).decisions[0].1
    }

    #[test]
    fn replacing_a_home_pays_for_tearing_down_and_moving() {
        let plan = plan(&[home(30_000.0)], &STOCK, &POLICY, |_| 2.0);
        let pressure = &plan.parcels[0];
        assert_eq!(pressure.displacement_cost, 2500.0);
        assert!((pressure.net_redevelopment_value - 30_000.0).abs() < 1e-6);
        assert!((pressure.pressure - 0.3).abs() < 1e-9);
        assert_eq!(plan.decisions[0].1, Verdict::Admitted);
        assert_eq!(plan.projects.len(), 1);
    }

    #[test]
    fn a_home_stays_unless_the_gain_is_a_quarter_of_its_worth() {
        assert_eq!(verdict(home(24_900.0), &STOCK, 2.0), Verdict::LowPressure);
        assert_eq!(verdict(home(25_100.0), &STOCK, 2.0), Verdict::Admitted);
    }

    #[test]
    fn a_protected_home_stays_whatever_the_gain() {
        let protected = Home {
            is_protected: true,
            ..home(500_000.0)
        };
        let plan = plan(&[protected], &STOCK, &POLICY, |_| 2.0);
        assert_eq!(plan.decisions[0].1, Verdict::Protected);
        assert!(plan.projects.is_empty());
        assert_eq!(plan.remaining_physical_capacity, STOCK.capacity);
    }

    #[test]
    fn a_home_stays_while_its_people_have_nowhere_to_go() {
        let verdict = |stock: HousingStock, spare| verdict(home(30_000.0), &stock, spare);
        assert_eq!(verdict(STOCK, 1.9), Verdict::LowerIncomeRelocation);
        let homeless = 1.0;
        let crowded = HousingStock { homeless, ..STOCK };
        assert_eq!(verdict(crowded, 2.0), Verdict::UnplacedResidents);
        let capacity = STOCK.population;
        let full = HousingStock { capacity, ..STOCK };
        assert_eq!(verdict(full, 2.0), Verdict::PhysicalCapacity);
    }
}
