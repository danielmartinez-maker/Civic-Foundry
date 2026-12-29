//! Staff, wear and repairs of service facilities.

use prism_domain::js_math::round;
use serde::{Deserialize, Serialize};

use crate::services::{Department, Service, ServiceType, Services, Upkeep};

/// Staff and condition change once in this many ticks.
const SHIFT_TICKS: u64 = 25;
const MOST_HIRES_PER_SHIFT: u64 = 3;
const MOST_STAFF_RATIO: f64 = 1.25;
/// Share of the required staff that can always be found outside the city.
const COMMUTER_SHARE: f64 = 0.5;
const BUILDING_WEAR: f64 = 0.6;
const FLEET_WEAR: f64 = 0.8;
/// Per shift, at the normal budget.
const MAINTENANCE: f64 = 0.75;
/// What a facility still does without power, by hand and with what its own generator makes.
const WITHOUT_POWER: f64 = 0.4;
/// Below it, half of the vehicles stand still.
const WORKING_FLEET_CONDITION: f64 = 40.0;
const PUPILS_PER_CLASSROOM: f64 = 24.0;
const MOST_PUPILS_PER_TEACHER: f64 = 32.0;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Asset {
    Building,
    Fleet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Limit {
    Staff,
    Condition,
    Fleet,
    Power,
    None,
}

/// How well a facility works at the moment.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    pub staffing_ratio: f64,
    pub vehicles_in_service: u32,
    pub effective_capacity: f64,
    pub effectiveness: f64,
    pub limiting_factor: Limit,
    /// Both are zero except in schools.
    pub classrooms: u32,
    pub teachers: u32,
}

/// What a repair changes.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Impact {
    pub effective_capacity: f64,
    pub vehicles_in_service: u32,
    pub recovery_ticks: f64,
}

/// What it takes to make a building or its vehicles as good as new.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenewalQuote {
    pub facility_id: String,
    pub asset: Asset,
    pub condition: f64,
    /// It is not possible above this condition.
    pub threshold: f64,
    pub eligible: bool,
    /// Zero if not possible.
    pub cost: f64,
    pub before: Impact,
    pub after: Impact,
}

/// For numbers between 0 and 1000 or so, with three digits.
pub(crate) fn round3(value: f64) -> f64 {
    round(value * 1000.0) / 1000.0
}

fn commuters(definition: &ServiceType) -> u64 {
    (f64::from(definition.required_staff) * COMMUTER_SHARE).ceil() as u64
}

impl Upkeep {
    /// A new building, where only commuters work yet.
    pub(crate) fn when_opened(definition: &ServiceType) -> Self {
        Self {
            staff: commuters(definition),
            resident_staff: 0,
            condition: 100.0,
            fleet_condition: 100.0,
        }
    }

    pub(crate) fn operation(&self, definition: &ServiceType) -> Operation {
        let required = f64::from(definition.required_staff);
        let staff = self.staff as f64;
        let staffing_ratio = (staff / required).min(MOST_STAFF_RATIO);
        let condition_factor = 0.5 + 0.5 * (self.condition / 100.0);
        let effectiveness = round3(staffing_ratio * condition_factor);

        let mut vehicles_in_service = 0;
        let mut fleet_share = 1.0;
        if let Some(fleet) = definition.fleet {
            // Every vehicle needs a crew. The rest of the staff runs the building.
            let crew = (definition.required_staff / (fleet.size + 1)).max(1);
            let broken = if self.fleet_condition < WORKING_FLEET_CONDITION {
                fleet.size / 2
            } else {
                0
            };
            let crews = self.staff / u64::from(crew);
            vehicles_in_service = crews.min(u64::from(fleet.size - broken)) as u32;
            fleet_share = f64::from(vehicles_in_service) / f64::from(fleet.size);
        }

        let mut classrooms = 0.0;
        let mut teachers = 0.0;
        let mut capacity = definition.capacity * effectiveness;
        if definition.is_school {
            classrooms = (definition.capacity / PUPILS_PER_CLASSROOM).ceil();
            teachers = (staff * classrooms / required + 1e-9)
                .floor()
                .min(classrooms);
            capacity = teachers * MOST_PUPILS_PER_TEACHER * condition_factor;
        }

        let mut worst = (Limit::Staff, staffing_ratio);
        for limit in [
            (Limit::Condition, condition_factor),
            (Limit::Fleet, fleet_share),
        ] {
            if limit.1 < worst.1 {
                worst = limit;
            }
        }
        Operation {
            staffing_ratio: round3(staffing_ratio),
            vehicles_in_service,
            effective_capacity: round3(capacity),
            effectiveness,
            limiting_factor: if worst.1 >= 0.999 {
                Limit::None
            } else {
                worst.0
            },
            classrooms: classrooms as u32,
            teachers: teachers as u32,
        }
    }

    /// How long a crew needs to get ready for the next call.
    fn recovery_ticks(&self, definition: &ServiceType) -> f64 {
        let Some(fleet) = definition.fleet else {
            return 0.0;
        };
        if definition.department == Department::Garbage {
            return 0.0;
        }
        let effectiveness = self.operation(definition).effectiveness;
        let crew = effectiveness.clamp(0.5, MOST_STAFF_RATIO);
        let condition = 0.5 + 0.5 * (self.fleet_condition / 100.0);
        round(fleet.turnaround_ticks / crew / condition)
    }

    fn impact(&self, definition: &ServiceType) -> Impact {
        let operation = self.operation(definition);
        Impact {
            effective_capacity: operation.effective_capacity,
            vehicles_in_service: operation.vehicles_in_service,
            recovery_ticks: self.recovery_ticks(definition),
        }
    }
}

impl Service {
    /// How well a school teaches this many pupils. Large classes learn less.
    pub(crate) fn teaching_quality(&self, enrolled: f64) -> f64 {
        let teachers = self.operation().teachers;
        if teachers == 0 || enrolled <= 0.0 {
            return 1.0;
        }
        let class = enrolled / f64::from(teachers);
        let room = MOST_PUPILS_PER_TEACHER - PUPILS_PER_CLASSROOM;
        let crowding = ((class - PUPILS_PER_CLASSROOM) / room).clamp(0.0, 1.0);
        round3(1.0 - 0.25 * crowding)
    }

    /// How long vehicles need after each call.
    pub(crate) fn recovery_ticks(&self) -> f64 {
        self.upkeep.recovery_ticks(&self.plan())
    }

    pub fn operation(&self) -> Operation {
        let mut operation = self.upkeep.operation(&self.plan());
        if self.power >= 1.0 {
            return operation;
        }
        let share = WITHOUT_POWER + (1.0 - WITHOUT_POWER) * self.power;
        operation.effective_capacity = round3(operation.effective_capacity * share);
        operation.effectiveness = round3(operation.effectiveness * share);
        // What holds it back the most.
        if share < 0.999 && share <= operation.staffing_ratio {
            operation.limiting_factor = Limit::Power;
        }
        operation
    }

    /// `None` for vehicles that it does not have.
    pub fn renewal(&self, asset: Asset) -> Option<RenewalQuote> {
        const WORN_BUILDING: f64 = 80.0;
        const WORN_FLEET: f64 = 70.0;
        /// Of the construction cost, to repair a building that is falling apart.
        const DEAREST_REPAIR: f64 = 0.5;

        let definition = &self.plan();
        let mut renewed = self.upkeep;
        let (condition, threshold, price) = match asset {
            Asset::Building => {
                let condition = std::mem::replace(&mut renewed.condition, 100.0);
                let missing = 100.0 - condition;
                // In cents, so that the percentage cancels out.
                let cents = round(definition.construction_cost * DEAREST_REPAIR * missing);
                (condition, WORN_BUILDING, cents / 100.0)
            }
            Asset::Fleet => {
                let fleet = definition.fleet?;
                let condition = std::mem::replace(&mut renewed.fleet_condition, 100.0);
                let price = f64::from(fleet.size) * fleet.cost_per_vehicle;
                (condition, WORN_FLEET, price)
            }
        };
        let eligible = condition <= threshold;
        let before = self.upkeep.impact(definition);
        Some(RenewalQuote {
            facility_id: self.id.clone(),
            asset,
            condition,
            threshold,
            eligible,
            cost: if eligible { price } else { 0.0 },
            before,
            after: if eligible {
                renewed.impact(definition)
            } else {
                before
            },
        })
    }
}

impl Services {
    /// Tells facilities which share of their power they get, by cell. Those that nobody
    /// knows about get all.
    pub(crate) fn power(&mut self, share: impl Fn(usize) -> Option<f64>) {
        for service in &mut self.list {
            service.power = share(service.cell).map_or(1.0, |it| it.clamp(0.0, 1.0));
        }
    }

    pub(crate) fn renew(&mut self, facility: usize, asset: Asset) {
        let upkeep = &mut self.list[facility].upkeep;
        match asset {
            Asset::Building => upkeep.condition = 100.0,
            Asset::Fleet => upkeep.fleet_condition = 100.0,
        }
    }

    /// Lays off residents if fewer than before are of working age. Then, if a
    /// shift is over, hires toward what the budget allows or lets one leave, wears
    /// everything down and maintains it. Returns whether there was a shift.
    pub fn advance_shift(&mut self, tick: u64, unemployed: u64, residents: u64) -> bool {
        let workforce = residents / 2;
        self.lay_off_residents(workforce);
        if self
            .last_shift
            .is_some_and(|last| tick < last.saturating_add(SHIFT_TICKS))
        {
            return false;
        }
        self.last_shift = Some(tick);
        let mut pool = unemployed.min(workforce.saturating_sub(self.resident_staff()));
        for at in self.by_name() {
            let definition = &self.list[at].plan();
            let funding = self.funding(definition.department) / 100.0;
            let paying = self.payment_ratio();
            let required = f64::from(definition.required_staff);
            // Funding is at most 1.5 times the normal budget.
            let target =
                round((required * funding * paying).min(required * MOST_STAFF_RATIO)) as u64;
            let upkeep = &mut self.list[at].upkeep;
            if upkeep.staff < target {
                let commuting = upkeep.staff - upkeep.resident_staff;
                let commuters_left = commuters(definition).saturating_sub(commuting);
                let hires = (target - upkeep.staff)
                    .min(MOST_HIRES_PER_SHIFT)
                    .min(pool + commuters_left);
                let from_city = hires.saturating_sub(commuters_left);
                pool -= from_city;
                upkeep.resident_staff += from_city;
                upkeep.staff += hires;
            } else if upkeep.staff > target {
                upkeep.staff -= 1;
                upkeep.resident_staff = upkeep.resident_staff.saturating_sub(1);
            }
            let maintenance = MAINTENANCE * funding * paying;
            let after_shift = |condition: f64, wear: f64| {
                round3((condition - wear + maintenance).clamp(0.0, 100.0))
            };
            upkeep.condition = after_shift(upkeep.condition, BUILDING_WEAR);
            upkeep.fleet_condition = if definition.fleet.is_some() {
                after_shift(upkeep.fleet_condition, FLEET_WEAR)
            } else {
                100.0
            };
        }
        true
    }

    /// Starts with the facility whose name comes last.
    fn lay_off_residents(&mut self, workforce: u64) {
        let mut excess = self.resident_staff().saturating_sub(workforce);
        if excess == 0 {
            return;
        }
        for at in self.by_name().into_iter().rev() {
            let upkeep = &mut self.list[at].upkeep;
            let leaving = upkeep.resident_staff.min(excess);
            upkeep.resident_staff -= leaving;
            upkeep.staff -= leaving;
            excess -= leaving;
        }
    }

    /// Residents who work in healthcare and at schools.
    pub fn care_staff(&self) -> u64 {
        let care = [Department::Healthcare, Department::Education];
        let staff = self.list.iter();
        let staff = staff.filter(|it| care.contains(&it.definition.department));
        staff.map(|it| it.upkeep.resident_staff).sum()
    }

    /// Residents who work at any of the facilities.
    pub fn resident_staff(&self) -> u64 {
        let staff = self
            .list
            .iter()
            .map(|service| service.upkeep.resident_staff);
        staff.sum()
    }

    /// How well a department works, on average. Without facilities, only its
    /// budget counts.
    pub fn effectiveness(&self, department: Department) -> f64 {
        const LEAST: f64 = 0.35;
        let facilities = self.of(department);
        if facilities.is_empty() {
            let share = LEAST + 0.65 * (self.funding(department) / 100.0);
            return (share.clamp(0.5, MOST_STAFF_RATIO) * self.payment_ratio()).max(LEAST);
        }
        let sum = facilities.iter().fold(0.0, |sum, &at| {
            sum + self.list[at].operation().effectiveness
        });
        (sum / facilities.len() as f64).clamp(LEAST, MOST_STAFF_RATIO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::ServiceKind;

    #[test]
    fn a_school_needs_a_teacher_for_every_classroom() {
        let school = ServiceKind::ElementarySchool.definition();
        let mut upkeep = Upkeep::when_opened(school);
        let opened = upkeep.operation(school);
        assert_eq!((opened.classrooms, opened.teachers), (5, 2));
        assert_eq!(opened.effective_capacity, 64.0);

        upkeep.staff = 15;
        assert_eq!(upkeep.operation(school).teachers, 5);
    }

    #[test]
    fn a_worn_fleet_keeps_half_of_its_vehicles_at_home() {
        let station = ServiceKind::FireStation.definition();
        let mut upkeep = Upkeep {
            staff: 12,
            ..Upkeep::when_opened(station)
        };
        assert_eq!(upkeep.operation(station).vehicles_in_service, 2);
        upkeep.fleet_condition = 39.999;
        assert_eq!(upkeep.operation(station).vehicles_in_service, 1);
    }

    #[test]
    fn a_facility_without_power_does_less() {
        let mut city = crate::city::City::living().ok().unwrap();
        for _ in 0..10 {
            city.step().unwrap();
        }
        assert!(city.services().list().iter().all(|it| it.power > 0.99));
        let mut service = city.services().list()[0].clone();
        let usual = service.operation();
        service.power = 0.0;
        let dark = service.operation();
        let share = dark.effective_capacity / usual.effective_capacity;
        assert!((share - WITHOUT_POWER).abs() < 0.01, "{share}");
        assert!(dark.effectiveness < usual.effectiveness);
        assert_eq!(dark.vehicles_in_service, usual.vehicles_in_service);
        assert_eq!(dark.limiting_factor, Limit::Power);
    }
}
