//! How full streets are and how fast traffic moves.

use prism_world::js_math::clamp01;
use serde::Serialize;

use crate::network::Network;
use crate::roads::RoadKind;
use crate::traffic::{Outcome, Purpose};

/// How much longer a full street takes. It rises with the fourth power of the traffic until
/// the street is full, and then with the traffic. Cars that do not fit wait behind it.
const SLOWDOWN: f64 = 3.0;
/// Trips that take this many times as long as on empty roads count as delayed.
const DELAYED: f64 = 1.25;
const BOTTLENECKS: usize = 5;

/// The traffic on a carriageway.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Congestion {
    /// Travelers in vehicles.
    pub weighted_vehicles: f64,
    pub utilization: f64,
    /// Share of the speed that is lost.
    pub congestion: f64,
    #[serde(rename = "averageSpeedCellsPerSecond")]
    pub cells_per_second: f64,
    #[serde(rename = "travelTimeTicks")]
    pub ticks: f64,
}

impl Congestion {
    pub fn of(road: RoadKind, weight: f64) -> Self {
        let utilization = weight / road.room();
        let square = f64::max(0.0, utilization) * utilization;
        // Where more stand than fit, as many as before get out in a tick.
        let rise = if utilization > 1.0 {
            utilization
        } else {
            square * square
        };
        let slowdown = 1.0 + SLOWDOWN * rise;
        let cells_per_second = road.cells_per_second() / slowdown;
        Self {
            weighted_vehicles: weight,
            utilization,
            congestion: clamp01(1.0 - cells_per_second / road.cells_per_second()),
            cells_per_second,
            ticks: road.free_flow_ticks() * slowdown,
        }
    }

    fn weighted_congestion(&self) -> f64 {
        self.congestion * self.weighted_vehicles
    }
}

/// The game's `TrafficAnalyticsSnapshot`. Averages are by travelers.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficReport {
    pub active_vehicle_count: usize,
    pub average_commute_ticks: f64,
    pub average_network_speed: f64,
    pub congestion_index: f64,
    pub delayed_trip_share: f64,
    pub job_accessibility: f64,
    pub commercial_accessibility: f64,
    /// The cells at the ends of the carriageways that cost travelers the most speed, worst
    /// first.
    pub worst_bottlenecks: Vec<[usize; 2]>,
}

impl TrafficReport {
    /// `streets` has one element per carriageway.
    pub(crate) fn of<'a>(
        network: &Network,
        streets: &[Congestion],
        outcomes: impl Iterator<Item = &'a Outcome> + Clone,
        vehicles: usize,
    ) -> Self {
        // Sums have to add up in the game's order. Streets are many, so this goes over them once.
        let (mut volume, mut speed, mut congestion) = (0.0, 0.0, 0.0);
        // Those that tie stay in that order.
        let mut worst: Vec<usize> = Vec::with_capacity(BOTTLENECKS + 1);
        // What the last of them costs, if there are enough.
        let mut least = f64::NEG_INFINITY;
        for &way in network.ways_by_ends() {
            let street = &streets[way];
            let weight = street.weighted_vehicles;
            volume += weight;
            speed += street.cells_per_second * weight;
            let cost = street.weighted_congestion();
            congestion += cost;
            if weight <= 0.0 || cost <= least {
                continue;
            }
            let is_worse = |&other: &usize| {
                let other = streets[other].weighted_congestion();
                other.total_cmp(&cost).is_ge()
            };
            let place = worst.partition_point(is_worse);
            worst.insert(place, way);
            worst.truncate(BOTTLENECKS);
            if let Some(&last) = worst.get(BOTTLENECKS - 1) {
                least = streets[last].weighted_congestion();
            }
        }
        let average = |sum: f64| if volume == 0.0 { 0.0 } else { sum / volume };

        let is_commute = |outcome: &&Outcome| outcome.purpose == Purpose::Commute;
        let commutes = outcomes
            .clone()
            .filter(is_commute)
            .filter(|outcome| outcome.success);
        let commuters = weight(commutes.clone());
        let everyone = weight(outcomes.clone());
        let delayed = weight(outcomes.clone().filter(|outcome| {
            !outcome.success || outcome.actual_ticks > outcome.free_flow_ticks * DELAYED
        }));

        Self {
            active_vehicle_count: vehicles,
            average_commute_ticks: if commuters == 0.0 {
                0.0
            } else {
                total(commutes.map(Outcome::weighted_ticks)) / commuters
            },
            average_network_speed: average(speed),
            congestion_index: clamp01(average(congestion)),
            delayed_trip_share: if everyone == 0.0 {
                0.0
            } else {
                clamp01(delayed / everyone)
            },
            job_accessibility: accessibility(outcomes.clone(), Purpose::Commute),
            commercial_accessibility: accessibility(outcomes, Purpose::Shopping),
            worst_bottlenecks: worst.into_iter().map(|way| network.ends_of(way)).collect(),
        }
    }
}

/// How many trips of a kind arrive, and how quickly, from 0 to 1.
fn accessibility<'a>(outcomes: impl Iterator<Item = &'a Outcome> + Clone, purpose: Purpose) -> f64 {
    let relevant = outcomes.filter(|outcome| outcome.purpose == purpose);
    let everyone = weight(relevant.clone());
    if everyone <= 0.0 {
        return 1.0;
    }
    let arrived = relevant.filter(|outcome| outcome.success);
    let arrivals = weight(arrived.clone());
    if arrivals <= 0.0 {
        return 0.0;
    }
    let average = total(arrived.map(Outcome::weighted_ticks)) / arrivals;
    let quality = 1.0 - average / purpose.longest_ticks();
    clamp01(clamp01(arrivals / everyone) * quality)
}

fn weight<'a>(outcomes: impl Iterator<Item = &'a Outcome>) -> f64 {
    total(outcomes.map(|outcome| outcome.weight))
}

/// Unlike `sum`, begins at positive zero as the game does.
fn total(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(0.0, |sum, value| sum + value)
}
