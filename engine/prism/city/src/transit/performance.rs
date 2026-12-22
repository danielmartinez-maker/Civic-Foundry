//! How well transit does, from `MobilityScheduler.ts`.

use std::collections::BTreeMap;

use prism_world::js_math::clamp01;

use super::passengers::weight;
use super::{Line, Transit};
use crate::economy::names::Number;

/// Ticks that people expect to lose if as many wait as fit in all vehicles.
const PRESSURE: f64 = 60.0;
const MOST_PRESSURE: f64 = 600.0;

/// What all lines did so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Performance {
    pub arrivals: f64,
    /// From 0 to 1.
    pub reliability: f64,
    /// How full vehicles are now, from 0 to 1.
    pub crowding: f64,
    pub cost: f64,
    pub fares: f64,
}

impl Line {
    fn reliability(&self) -> f64 {
        let ticks = self.ledger.vehicle_ticks;
        if ticks == 0 {
            return 1.0;
        }
        clamp01(1.0 - self.ledger.delay_ticks / ticks as f64)
    }
}

impl Transit {
    /// Only counts some of the lines.
    pub(crate) fn performance(&self, is_counted: impl Fn(Number) -> bool) -> Performance {
        let lines = || {
            let lines = self.lines.iter();
            lines
                .filter(|(number, _)| is_counted(**number))
                .map(|(_, line)| line)
        };
        let total = |value: fn(&Line) -> f64| lines().fold(0.0, |sum, line| sum + value(line));
        let time = |line: &Line| f64::max(1.0, line.ledger.vehicle_ticks as f64);
        let all_time = lines().fold(0.0, |sum, line| sum + time(line));
        let reliability = lines().fold(0.0, |sum, line| sum + line.reliability() * time(line));
        let vehicles = self.vehicles.values();
        let onboard = vehicles.fold(0.0, |sum, vehicle| sum + weight(&vehicle.onboard));
        let room: u64 = self.vehicles.values().map(|vehicle| vehicle.capacity).sum();
        Performance {
            arrivals: total(|line| line.ledger.completed_passenger_weight),
            reliability: if all_time == 0.0 {
                1.0
            } else {
                reliability / all_time
            },
            crowding: if room == 0 {
                0.0
            } else {
                clamp01(onboard / room as f64)
            },
            cost: total(|line| line.ledger.operating_cost),
            fares: total(|line| line.ledger.fare_revenue),
        }
    }

    /// Ticks that people expect to lose because others wait too.
    pub(crate) fn pressure(&self) -> f64 {
        let mut queues: Vec<_> = self.queues.list().iter().collect();
        queues.sort_by_cached_key(|queue| queue.platform.name());
        let mut waiting: BTreeMap<Number, f64> = BTreeMap::new();
        for queue in queues {
            *waiting.entry(queue.platform.line).or_default() += weight(&queue.cohorts);
        }
        let (mut everyone, mut lost) = (0.0, 0.0);
        for (line, waiting) in waiting {
            let vehicles = self.vehicles.values().filter(|it| it.line == line);
            let room: u64 = vehicles.map(|vehicle| vehicle.capacity).sum();
            let pressure = if room == 0 {
                MOST_PRESSURE
            } else {
                f64::min(MOST_PRESSURE, waiting / room as f64 * PRESSURE)
            };
            everyone += waiting;
            lost += pressure * waiting;
        }
        if everyone > 0.0 { lost / everyone } else { 0.0 }
    }
}
