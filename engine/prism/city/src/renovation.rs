//! What it costs to renovate a building or to use it for something else, from
//! `RenovationSystem.ts`.

use prism_domain::buildings::{
    Building, BuildingStatus, Lifecycle, Project, ProjectKind, ProjectPhase, RenovationScope, Use,
};
use prism_world::js_math::{clamp, max, min};

use crate::building_types::Typology;
use crate::projects::TICKS_PER_YEAR;

/// Renovations have to earn this share of what they cost.
pub const LEAST_RETURN: f64 = 0.1;

#[derive(Debug)]
pub struct Scope {
    kind: RenovationScope,
    /// Share of what the building would cost new.
    cost: f64,
    ticks: f64,
    /// The condition that every part has afterwards, at least.
    condition: f64,
    /// Share of the age that stays.
    age: f64,
    /// Whether nobody can be inside.
    pub needs_vacancy: bool,
    pub risk: f64,
}

pub static LIGHT: Scope = Scope {
    kind: RenovationScope::Light,
    cost: 180.0 / 2_100.0,
    ticks: 20.0,
    condition: 68.0,
    age: 0.9,
    needs_vacancy: false,
    risk: 0.1,
};
pub static MAJOR: Scope = Scope {
    kind: RenovationScope::Major,
    cost: 520.0 / 2_100.0,
    ticks: 55.0,
    condition: 82.0,
    age: 0.55,
    needs_vacancy: true,
    risk: 0.18,
};
pub static GUT: Scope = Scope {
    kind: RenovationScope::Gut,
    cost: 900.0 / 2_100.0,
    ticks: 90.0,
    condition: 94.0,
    age: 0.25,
    needs_vacancy: true,
    risk: 0.25,
};

impl Scope {
    /// The condition of a building afterwards.
    pub fn condition_of(&self, building: &Building) -> f64 {
        max(building.lifecycle.condition, self.condition)
    }

    /// The maintenance that a building still lacks afterwards. The work makes up for as
    /// much as it costs.
    pub fn backlog_of(&self, building: &Building, typology: &Typology) -> f64 {
        let cost = building.gross_floor_area_m2 * typology.cost_per_m2 * self.cost;
        max(0.0, building.lifecycle.maintenance_backlog - cost)
    }

    /// What it would cost. None if it does not pay off for a building that is worth
    /// `now` and would be worth `after`.
    pub fn quote(
        &'static self,
        building: &Building,
        typology: &Typology,
        now: f64,
        after: f64,
        interest_rate: f64,
    ) -> Option<Quote> {
        let cost = building.gross_floor_area_m2 * typology.cost_per_m2 * self.cost;
        let interest = cost * interest_rate * (self.ticks / TICKS_PER_YEAR);
        let investment = cost + interest;
        let gain = after - now;
        let expected_return = if investment > 0.0 {
            (gain - investment) / investment
        } else if gain > 0.0 {
            f64::INFINITY
        } else {
            0.0
        };
        let pays_off = after > now && expected_return >= LEAST_RETURN;
        pays_off.then_some(Quote {
            scope: self,
            investment,
            expected_return,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Quote {
    pub scope: &'static Scope,
    pub investment: f64,
    pub expected_return: f64,
}

impl Quote {
    /// Starts the work, also for a new use.
    pub fn start(&self, building: &mut Building, tick: f64, destination: Option<Use>) {
        let Scope {
            ticks,
            condition,
            age,
            ..
        } = *self.scope;
        let before = &building.lifecycle;
        let project = Project {
            phase: ProjectPhase::FitOut,
            started_tick: Some(tick),
            completion_tick: Some(tick + ticks),
            progress: 0.0,
            kind: Some(match destination {
                Some(_) => ProjectKind::AdaptiveReuse,
                None => ProjectKind::Renovation,
            }),
            renovation_scope: Some(self.scope.kind),
            target_condition: Some(max(before.condition, condition)),
            target_structural_condition: Some(max(before.structural_condition, condition)),
            target_systems_condition: Some(max(before.systems_condition, condition)),
            target_exterior_condition: Some(max(before.exterior_condition, condition)),
            target_effective_age: Some(min(before.effective_age, before.effective_age * age)),
            destination_use: destination,
        };
        building.status = BuildingStatus::Renovation;
        building.project = Some(project);
    }
}

/// Goes on with the work on a building, and returns whether it is done now.
pub fn advance(building: &mut Building, tick: f64) -> bool {
    if building.status != BuildingStatus::Renovation {
        return false;
    }
    let Some(work) = building.project.as_mut().and_then(Work::on) else {
        return false;
    };
    if tick < work.end {
        let duration = max(1.0, work.end - work.start);
        work.project.progress = clamp((tick - work.start) / duration, 0.0, 1.0);
        return false;
    }

    work.project.phase = ProjectPhase::None;
    work.project.progress = 1.0;
    let destination = work.project.destination_use;
    let is_major = work.scope != RenovationScope::Light;
    let before = &building.lifecycle;
    let condition = max(before.condition, work.condition);
    building.lifecycle = Lifecycle {
        age_ticks: before.age_ticks,
        condition,
        structural_condition: max(before.structural_condition, work.structural_condition),
        systems_condition: max(before.systems_condition, work.systems_condition),
        exterior_condition: max(before.exterior_condition, work.exterior_condition),
        maintenance_backlog: 0.0,
        deferred_maintenance_ticks: 0.0,
        last_major_renovation_tick: if is_major {
            Some(tick)
        } else {
            before.last_major_renovation_tick
        },
        effective_age: min(before.effective_age, work.effective_age),
        vacancy_duration_ticks: 0.0,
        distress_score: clamp((100.0 - condition) * 0.35, 0.0, 100.0),
    };
    building.status = BuildingStatus::Occupied;
    if let Some(destination) = destination {
        let uses = &mut building.entitlement.approved_uses;
        uses.push(destination);
        uses.sort();
        uses.dedup();
    }
    true
}

/// A renovation with all that a save has to tell about it.
struct Work<'a> {
    project: &'a mut Project,
    scope: RenovationScope,
    start: f64,
    end: f64,
    condition: f64,
    structural_condition: f64,
    systems_condition: f64,
    exterior_condition: f64,
    effective_age: f64,
}

impl<'a> Work<'a> {
    fn on(project: &'a mut Project) -> Option<Self> {
        (project.phase == ProjectPhase::FitOut).then_some(())?;
        Some(Self {
            scope: project.renovation_scope?,
            start: project.started_tick?,
            end: project.completion_tick?,
            condition: project.target_condition?,
            structural_condition: project.target_structural_condition?,
            systems_condition: project.target_systems_condition?,
            exterior_condition: project.target_exterior_condition?,
            effective_age: project.target_effective_age?,
            project,
        })
    }
}
