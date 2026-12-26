//! How buildings age, and what it takes to keep them up.

use prism_domain::buildings::{Building, Lifecycle};
use prism_world::js_math::{clamp, max, min};

use crate::building_types::Typology;
use crate::projects::TICKS_PER_YEAR;

/// Buildings age this often.
pub const TICKS: f64 = 50.0;
const YEARS: f64 = TICKS / TICKS_PER_YEAR;
/// What a building loses in each round under a meter of water or more, in percent.
const SOAKED_STRUCTURE: f64 = 0.5;
const SOAKED_SYSTEMS: f64 = 2.5;
const SOAKED_EXTERIOR: f64 = 1.5;
/// In meters. More water is not worse.
const FULL_DAMAGE_DEPTH: f64 = 1.0;
/// Costs below this are none.
const NOTHING: f64 = 1e-9;

/// How a building was used and looked after since it last aged. All but the money go
/// from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Care {
    /// What was spent on maintenance.
    pub maintenance: f64,
    pub occupancy: f64,
    pub environmental_stress: f64,
    pub service_stress: f64,
}

/// What a building costs to keep up until it ages again.
pub fn maintenance_cost(building: &Building, typology: &Typology) -> f64 {
    let age = max(0.0, building.lifecycle.effective_age);
    let age_factor = 1.0 + min(age, 100.0) / 100.0;
    building.gross_floor_area_m2
        * typology.maintenance_cost_per_m2
        * age_factor
        * max(0.5, typology.complexity_factor)
}

/// The state of a building after it stood in water of this depth for a round. It takes a
/// share of the usual damage, which is its `weakness`.
pub fn soak(before: &Lifecycle, depth: f64, weakness: f64) -> Lifecycle {
    let share = clamp(depth / FULL_DAMAGE_DEPTH, 0.0, 1.0) * weakness;
    damage(
        before,
        [SOAKED_STRUCTURE, SOAKED_SYSTEMS, SOAKED_EXTERIOR].map(|loss| loss * share),
    )
}

/// The state of a building that lost so many points of its structure, systems and exterior.
pub fn damage(before: &Lifecycle, points: [f64; 3]) -> Lifecycle {
    let [structure, systems, exterior] = points;
    let structural_condition = max(0.0, before.structural_condition - structure);
    let systems_condition = max(0.0, before.systems_condition - systems);
    let exterior_condition = max(0.0, before.exterior_condition - exterior);
    Lifecycle {
        condition: overall(structural_condition, systems_condition, exterior_condition),
        structural_condition,
        systems_condition,
        exterior_condition,
        ..before.clone()
    }
}

/// The state of a building after so many points of its structure, systems and exterior
/// were repaired.
pub fn restore(before: &Lifecycle, points: [f64; 3]) -> Lifecycle {
    let [structure, systems, exterior] = points;
    let structural_condition = min(100.0, before.structural_condition + structure);
    let systems_condition = min(100.0, before.systems_condition + systems);
    let exterior_condition = min(100.0, before.exterior_condition + exterior);
    Lifecycle {
        condition: overall(structural_condition, systems_condition, exterior_condition),
        structural_condition,
        systems_condition,
        exterior_condition,
        ..before.clone()
    }
}

/// The condition of a building from that of its parts.
fn overall(structure: f64, systems: f64, exterior: f64) -> f64 {
    clamp(
        structure * 0.4 + systems * 0.35 + exterior * 0.25,
        0.0,
        100.0,
    )
}

/// The state of a building after it was used like this.
pub fn age(building: &Building, typology: &Typology, care: &Care) -> Lifecycle {
    let before = &building.lifecycle;
    let needed = maintenance_cost(building, typology);
    let share_of_needed = |amount: f64| {
        if needed > NOTHING {
            amount / needed
        } else {
            0.0
        }
    };
    let missing = max(0.0, needed - care.maintenance);
    let extra = max(0.0, care.maintenance - needed);
    let caught_up = min(before.maintenance_backlog, extra * 0.75);
    let backlog = max(0.0, before.maintenance_backlog + missing - caught_up);
    let deferred_ticks = if missing > NOTHING {
        before.deferred_maintenance_ticks + TICKS
    } else {
        max(0.0, before.deferred_maintenance_ticks - TICKS)
    };

    let is_empty = care.occupancy < 0.2;
    let vacant_ticks = before.vacancy_duration_ticks;
    let vacant_ticks = if is_empty {
        vacant_ticks + TICKS
    } else if care.occupancy >= 0.5 {
        max(0.0, vacant_ticks - TICKS * 2.0)
    } else {
        max(0.0, vacant_ticks - TICKS * 0.25)
    };

    let effective_age = max(0.0, before.effective_age + YEARS);
    let age_stress = min(2.0, effective_age / 50.0);
    let vacancy_stress = if is_empty {
        1.0 - care.occupancy
    } else {
        max(0.0, 0.35 - care.occupancy) * 0.5
    };
    let crowding_stress = if care.occupancy > 0.9 {
        (care.occupancy - 0.9) * 2.0
    } else if is_empty {
        (0.2 - care.occupancy) * 0.5
    } else {
        0.0
    };
    let backlog_stress = min(3.0, share_of_needed(backlog));
    let usual = YEARS * (0.45 + age_stress * 0.35);
    let neglect = YEARS * (share_of_needed(missing) * 2.4 + backlog_stress * 0.55);
    let vacancy = YEARS * vacancy_stress * 2.0;
    let crowding = YEARS * crowding_stress * 0.7;
    let environment = YEARS * care.environmental_stress;
    let services = YEARS * care.service_stress * 0.7;
    let repair = min(0.75 * YEARS, share_of_needed(extra) * 0.5);

    let percent = |value: f64| clamp(value, 0.0, 100.0);
    let structural_condition = percent(
        before.structural_condition
            - usual * 0.55
            - neglect * 0.4
            - vacancy * 0.15
            - environment * 0.25
            + repair * 0.35,
    );
    let systems_condition = percent(
        before.systems_condition - usual * 0.9 - neglect * 1.1 - crowding * 0.7 - services * 0.65
            + repair * 0.9,
    );
    let exterior_condition = percent(
        before.exterior_condition
            - usual * 0.75
            - neglect * 0.7
            - vacancy * 1.1
            - environment * 1.15
            + repair * 0.75,
    );
    let condition = overall(structural_condition, systems_condition, exterior_condition);
    let distress = (100.0 - condition) * 0.62
        + min(20.0, vacant_ticks / TICKS_PER_YEAR * 5.0)
        + min(18.0, backlog_stress * 6.0)
        + min(10.0, deferred_ticks / TICKS_PER_YEAR * 2.5);

    Lifecycle {
        age_ticks: before.age_ticks + TICKS,
        condition,
        structural_condition,
        systems_condition,
        exterior_condition,
        maintenance_backlog: backlog,
        deferred_maintenance_ticks: deferred_ticks,
        last_major_renovation_tick: before.last_major_renovation_tick,
        effective_age,
        vacancy_duration_ticks: vacant_ticks,
        distress_score: percent(distress),
    }
}

/// The share of the usual rent that a building in this condition gets.
pub fn rent_factor(condition: f64) -> f64 {
    let value = clamp(condition, 0.0, 100.0);
    if value >= 80.0 {
        0.95 + ((value - 80.0) / 20.0) * 0.05
    } else if value >= 60.0 {
        0.88 + ((value - 60.0) / 20.0) * 0.07
    } else if value >= 35.0 {
        0.7 + ((value - 35.0) / 25.0) * 0.18
    } else if value >= 20.0 {
        0.5 + ((value - 20.0) / 15.0) * 0.2
    } else {
        0.3 + (value / 20.0) * 0.2
    }
}
