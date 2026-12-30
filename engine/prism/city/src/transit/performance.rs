//! How well transit does.

use std::collections::BTreeMap;

use prism_world::js_math::clamp01;

use super::passengers::weight;
use super::{Line, Transit, modes};
use crate::economy::names::LineNumber;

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
    pub(crate) fn performance(&self, is_counted: impl Fn(LineNumber) -> bool) -> Performance {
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

    /// Ticks that people expect to lose because others wait for the same line, for each line for
    /// which someone waits, with how many do.
    fn pressures(&self) -> BTreeMap<LineNumber, (f64, f64)> {
        let mut waiting: BTreeMap<LineNumber, f64> = BTreeMap::new();
        for queue in self.queues.list() {
            *waiting.entry(queue.platform.line).or_default() += weight(&queue.cohorts);
        }
        let mut room: BTreeMap<LineNumber, u64> = BTreeMap::new();
        for vehicle in self.vehicles.values() {
            *room.entry(vehicle.line).or_default() += vehicle.capacity;
        }
        let pressures = waiting.into_iter().map(|(line, waiting)| {
            // If none is on its way, one comes some time.
            let least = modes::mode(self.lines[&line].mode).capacity;
            let room = room.get(&line).copied().unwrap_or(0).max(least);
            let lost = f64::min(MOST_PRESSURE, waiting / room as f64 * PRESSURE);
            (line, (lost, waiting))
        });
        pressures.collect()
    }

    /// Ticks that people expect to lose on each line because others wait too. Lines for which
    /// nobody waits are left out.
    pub(crate) fn crowds(&self) -> BTreeMap<LineNumber, f64> {
        let pressures = self.pressures().into_iter();
        pressures.map(|(line, (lost, _))| (line, lost)).collect()
    }

    /// The same for most of those who wait.
    pub(crate) fn pressure(&self) -> f64 {
        let pressures = self.pressures();
        let everyone = pressures.values().fold(0.0, |sum, it| sum + it.1);
        let lost = pressures.values().fold(0.0, |sum, it| sum + it.0 * it.1);
        if everyone > 0.0 { lost / everyone } else { 0.0 }
    }
}
