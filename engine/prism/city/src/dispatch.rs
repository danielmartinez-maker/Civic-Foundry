//! Who answers a call.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use prism_domain::cadastre::id_order::compare_ids;

use crate::calls::{Call, CallKind, Calls};
use crate::coverage::Streets;
use crate::network::Network;
use crate::responders::{Responders, Trip};
use crate::routes::Route;
use crate::services::{Department, Services};

const TOLERANCE: f64 = 1e-9;
/// Fires this bad, or that wait this long, may be answered from another district.
const URGENT: f64 = 0.8;
const LONGEST_WAIT_FOR_OWN_DISTRICT: u64 = 20;
/// Patients who have waited this long go first.
const LONGEST_WAIT_FOR_AMBULANCE: f64 = 300.0;

impl Call {
    /// From 0 to 1. Patients become more urgent while they wait.
    pub fn urgency(&self, tick: u64) -> f64 {
        if self.kind == CallKind::Medical {
            let waited = self.waited(tick) as f64;
            f64::min(1.0, self.severity + waited / LONGEST_WAIT_FOR_AMBULANCE)
        } else {
            self.severity
        }
    }

    /// Who is answered first.
    pub(crate) fn order(&self, other: &Self, tick: u64) -> Ordering {
        let most_urgent = other.urgency(tick).total_cmp(&self.urgency(tick));
        most_urgent
            .then_with(|| self.created.cmp(&other.created))
            .then_with(|| compare_ids(&self.name, &other.name))
    }
}

/// Whether help comes from the right district. The lowest is best.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Nearness {
    Own,
    Unknown,
    Other,
}

struct Offer {
    nearness: Nearness,
    facility: usize,
    cost: f64,
    trip: Trip,
}

/// Facilities of a department that can send a vehicle, in the order of their names.
struct Ready {
    facility: usize,
    nearness: Nearness,
    /// Junctions beside it.
    homes: Vec<usize>,
}

impl Network {
    /// The cells along a route, and none if it leads nowhere.
    pub(crate) fn cells_of(&self, route: &Route) -> Vec<usize> {
        if route.carriageways.is_empty() {
            return Vec::new();
        }
        let junctions = route.junctions.iter();
        junctions.map(|&at| self.junctions()[at].cell).collect()
    }
}

/// Sends a vehicle to each waiting call that one can reach. `is_used` tells whether
/// the building at a cell is, and `districts` has the one of each cell.
pub(crate) fn send_waiting(
    calls: &mut Calls,
    responders: &mut Responders,
    services: &Services,
    streets: Streets,
    is_used: impl Fn(usize) -> bool,
    districts: &[Option<usize>],
    tick: u64,
) {
    let mut facilities: HashMap<Department, Vec<usize>> = HashMap::new();
    let waiting = calls.waiting().into_iter();
    // Often everyone is busy, and then many calls wait. Nobody comes back while calls are
    // answered.
    let can_change = |call: &&Call| {
        let department = call.kind.department();
        let ready = facilities.entry(department).or_insert_with(|| {
            let mut ready = services.of(department);
            ready.retain(|&facility| responders.idle_at(facility).is_some());
            ready
        });
        !ready.is_empty() || !is_used(call.building)
    };
    let waiting = waiting.filter(can_change);
    let mut waiting: Vec<_> = waiting.map(|call| (call.urgency(tick), call)).collect();
    // As `Call::order`, but they are in the order of their names already.
    waiting.sort_by(|(urgency, call), (other_urgency, other)| {
        let most_urgent = other_urgency.total_cmp(urgency);
        most_urgent.then_with(|| call.created.cmp(&other.created))
    });
    let waiting: Vec<_> = waiting.into_iter().map(|(_, call)| call.clone()).collect();
    for call in waiting {
        if !is_used(call.building) {
            calls.give_up(&call.name, tick);
            continue;
        }
        let department = call.kind.department();
        let facilities = facilities.entry(department).or_default();
        if facilities.is_empty() {
            continue;
        }
        let ends = match &call.crash {
            Some(site) => Vec::from_iter(streets.network.junction_at(site.anchor)),
            None => streets.doors(call.building),
        };
        let ready = ready(&call, facilities, services, streets, districts, tick);
        let Some(offer) = best_offer(&call, &ends, &ready, services, streets) else {
            continue;
        };
        let vehicle = responders.idle_at(offer.facility).map(String::from);
        if let Some(vehicle) = vehicle {
            responders.send(&vehicle, call.name.clone(), offer.trip);
            calls.answer(&call.name, offer.facility, vehicle, tick);
            if responders.idle_at(offer.facility).is_none() {
                facilities.retain(|&it| it != offer.facility);
            }
        }
    }
}

fn ready(
    call: &Call,
    facilities: &[usize],
    services: &Services,
    streets: Streets,
    districts: &[Option<usize>],
    tick: u64,
) -> Vec<Ready> {
    let own = match call.kind {
        CallKind::Fire => districts[call.building],
        _ => None,
    };
    let is_open_to_all =
        call.severity >= URGENT || call.waited(tick) >= LONGEST_WAIT_FOR_OWN_DISTRICT;
    let facilities = facilities.iter();
    facilities
        .filter_map(|&facility| {
            let cell = services.list()[facility].cell;
            let nearness = match (own, districts[cell]) {
                (None, _) => Nearness::Own,
                (Some(_), None) => Nearness::Unknown,
                (own, other) if own == other => Nearness::Own,
                _ => Nearness::Other,
            };
            if nearness == Nearness::Other && !is_open_to_all {
                return None;
            }
            Some(Ready {
                facility,
                nearness,
                homes: streets.doors(cell),
            })
        })
        .collect()
}

fn best_offer(
    call: &Call,
    ends: &[usize],
    ready: &[Ready],
    services: &Services,
    streets: Streets,
) -> Option<Offer> {
    if ends.is_empty() || ready.is_empty() {
        return None;
    }
    let department = call.kind.department();
    let effectiveness = services.effectiveness(department);
    let network = streets.network;
    let cost = |way| department.ticks_along(streets, way);
    let routes = |start, ends: &HashSet<_>| network.cheapest_routes(start, ends, cost);
    let homes: HashSet<_> = ready.iter().flat_map(|ready| &ready.homes).collect();
    let homes = homes.into_iter().copied().collect();
    let back: HashMap<_, _> = ends.iter().map(|&end| (end, routes(end, &homes))).collect();
    let all_ends = ends.iter().copied().collect();

    let mut best: Option<Offer> = None;
    for from in ready {
        let fleet = services.list()[from.facility].definition.fleet;
        let preparation = fleet.map_or(0.0, |fleet| fleet.turnaround_ticks) / effectiveness;
        for &home in &from.homes {
            let out = routes(home, &all_ends);
            for &end in ends {
                let (Some(out), Some(back)) = (out.get(&end), back[&end].get(&home)) else {
                    continue;
                };
                let cost = out.cost + preparation;
                // Among equal ones, the first is taken: they come in the order of
                // their names.
                let is_better = best.as_ref().is_none_or(|best| {
                    from.nearness < best.nearness
                        || from.nearness == best.nearness && cost < best.cost - TOLERANCE
                });
                if is_better {
                    best = Some(Offer {
                        nearness: from.nearness,
                        facility: from.facility,
                        cost,
                        trip: Trip {
                            home: network.junctions()[home].cell,
                            destination: network.junctions()[end].cell,
                            way_out: network.cells_of(out),
                            way_back: network.cells_of(back),
                        },
                    });
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calls::Response;
    use prism_domain::compat::city_save::SavedCallStatus;

    fn call(name: &str, kind: CallKind, severity: f64) -> Call {
        Call {
            name: String::from(name),
            kind,
            building: 0,
            created: 100,
            severity,
            status: SavedCallStatus::Waiting,
            response: Response {
                facility: None,
                vehicle: None,
                started: None,
                arrived: None,
            },
            completed: None,
            delay: 0,
            crash: None,
        }
    }

    #[test]
    fn patients_become_as_urgent_as_can_be_within_300_ticks() {
        let patient = call("service-job:1", CallKind::Medical, 0.5);
        let urgency = [100, 130, 249, 250, 500].map(|tick| patient.urgency(tick));
        assert_eq!(urgency[..2], [0.5, 0.6]);
        assert!(urgency[2] < 1.0);
        assert_eq!(urgency[3..], [1.0, 1.0]);
        let fire = call("service-job:2", CallKind::Fire, 0.5);
        assert_eq!(fire.urgency(500), 0.5);
    }

    #[test]
    fn the_most_urgent_call_is_first_and_then_the_oldest() {
        let worse = call("service-job:3", CallKind::Fire, 0.7);
        let first = call("service-job:1", CallKind::Fire, 0.5);
        let second = call("service-job:2", CallKind::Fire, 0.5);
        let mut calls = [&second, &worse, &first];
        calls.sort_by(|a, b| a.order(b, 100));
        assert_eq!(calls, [&worse, &first, &second]);
    }
}
