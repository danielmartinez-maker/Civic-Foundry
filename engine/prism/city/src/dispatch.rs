//! Who answers a call.

use std::cmp::Ordering;
use std::collections::HashMap;

use prism_domain::cadastre::id_order::compare_ids;

use crate::calls::{Call, CallKind, Calls};
use crate::coverage::Streets;
use crate::ecs::Workers;
use crate::finder::{Finder, least_per_cell};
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
/// Who is this much later than the first is not looked at closely. That is far more than sums in
/// another order can differ.
const MARGIN: f64 = 1e-3;
/// How many calls look for a vehicle at the same time.
const AT_ONCE: usize = 8;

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

#[derive(Clone, Debug, PartialEq)]
struct Offer {
    nearness: Nearness,
    facility: usize,
    cost: f64,
    trip: Trip,
}

/// Facilities of a department that can send a vehicle, in the order of their names.
#[derive(Clone, Debug)]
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
#[expect(clippy::too_many_arguments, reason = "all say who can go where")]
pub(crate) fn send_waiting(
    cores: &Workers,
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
    let (gone, waiting): (Vec<_>, Vec<_>) =
        (waiting.into_iter()).partition(|call| !is_used(call.building));
    for call in gone {
        calls.give_up(&call.name, tick);
    }

    let fastest = facilities.iter().filter(|it| !it.1.is_empty());
    let fastest = fastest.map(|(&department, _)| {
        let cost = |way| department.ticks_along(streets, way);
        (department, least_per_cell(streets.network, cost))
    });
    let fastest: HashMap<_, _> = fastest.collect();
    // The most urgent choose first. Usually they do not want the same vehicle, so several look
    // at the same time as if they were alone. Only if somebody took the last one of a place do
    // those who wanted it look again.
    let mut offers: Vec<Option<Option<Offer>>> = vec![None; waiting.len()];
    for (at, call) in waiting.iter().enumerate() {
        // Without the others, the best one stays the best. Where nobody can go, nobody can later.
        let ready_for = |at: usize| &facilities[&waiting[at].kind.department()];
        if ready_for(at).is_empty() {
            continue;
        }
        let is_known = |at: usize| match &offers[at] {
            Some(Some(offer)) => ready_for(at).contains(&offer.facility),
            Some(None) => true,
            None => false,
        };
        if !is_known(at) {
            let mut left: HashMap<_, _> = facilities
                .iter()
                .map(|(&department, it)| (department, it.len()))
                .collect();
            // No more than there are places, as the others would hardly get one.
            let unknown = (at..waiting.len()).filter(|&at| {
                let left = left.get_mut(&waiting[at].kind.department());
                let Some(left) = left.filter(|left| **left > 0 && !is_known(at)) else {
                    return false;
                };
                *left -= 1;
                true
            });
            let some: Vec<_> = unknown.take(AT_ONCE).collect();
            let find = |finders: &mut HashMap<_, _>, at: usize| {
                let call: &Call = &waiting[some[at]];
                let department = call.kind.department();
                let finder = finders.entry(department).or_insert_with(|| {
                    let cost = move |way| department.ticks_along(streets, way);
                    Finder::new(streets.network, cost, fastest[&department])
                });
                let ends = match &call.crash {
                    Some(site) => Vec::from_iter(streets.network.junction_at(site.anchor)),
                    None => streets.doors(call.building),
                };
                let ready = ready(
                    call,
                    &facilities[&department],
                    services,
                    streets,
                    districts,
                    tick,
                );
                best_offer(call, &ends, &ready, services, finder)
            };
            let found = cores.map(some.len(), HashMap::new, find);
            for (at, offer) in some.into_iter().zip(found) {
                offers[at] = Some(offer);
            }
        }
        let Some(offer) = offers[at].take().flatten() else {
            continue;
        };
        let vehicle = responders.idle_at(offer.facility).map(String::from);
        if let Some(vehicle) = vehicle {
            responders.send(&vehicle, call.name.clone(), offer.trip);
            calls.answer(&call.name, offer.facility, vehicle, tick);
            if responders.idle_at(offer.facility).is_none()
                && let Some(facilities) = facilities.get_mut(&call.kind.department())
            {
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
        CallKind::Police | CallKind::Medical | CallKind::Garbage => None,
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

/// The best offer. It looks from the call outwards, as most facilities are far away.
fn best_offer(
    call: &Call,
    ends: &[usize],
    ready: &[Ready],
    services: &Services,
    finder: &mut Finder<impl Fn(usize) -> f64>,
) -> Option<Offer> {
    let department = call.kind.department();
    let effectiveness = services.effectiveness(department);
    let preparation = |facility: usize| {
        let fleet = services.list()[facility].definition.fleet;
        fleet.map_or(0.0, |fleet| fleet.turnaround_ticks) / effectiveness
    };
    nearest_offer(ends, ready, preparation, finder)
}

fn nearest_offer(
    ends: &[usize],
    ready: &[Ready],
    preparation: impl Fn(usize) -> f64,
    finder: &mut Finder<impl Fn(usize) -> f64>,
) -> Option<Offer> {
    if ends.is_empty() {
        return None;
    }
    for nearness in [Nearness::Own, Nearness::Unknown, Nearness::Other] {
        let group: Vec<_> = ready.iter().filter(|it| it.nearness == nearness).collect();
        let Some((near, longest)) = nearest(ends, &group, &preparation, finder) else {
            continue;
        };
        let offer = compare(ends, &near, &preparation, finder);
        // Somebody may get there, but not back.
        let is_nearest = offer.as_ref().is_some_and(|offer| offer.cost <= longest);
        return if is_nearest {
            offer
        } else {
            let homes = ready.iter().flat_map(|it| &it.homes).copied();
            finder.look_around(ends, homes, |_, _| f64::INFINITY);
            compare(ends, ready, &preparation, finder)
        };
    }
    None
}

/// Those that can be there about as soon as the first, and until when they are. `None` if nobody
/// can get there.
fn nearest(
    ends: &[usize],
    ready: &[&Ready],
    preparation: impl Fn(usize) -> f64,
    finder: &mut Finder<impl Fn(usize) -> f64>,
) -> Option<(Vec<Ready>, f64)> {
    // By junction, the least preparation of those who start there.
    let mut homes: HashMap<usize, f64> = HashMap::new();
    for it in ready {
        let preparation = preparation(it.facility);
        for &home in &it.homes {
            let least = homes.entry(home).or_insert(preparation);
            *least = least.min(preparation);
        }
    }
    let shortest = homes.values().copied().min_by(f64::total_cmp)?;
    let mut first = f64::INFINITY;
    let costs = finder.look_around(ends, homes.keys().copied(), |home, cost| {
        first = first.min(cost + homes[&home]);
        // Everyone farther away is later, however soon they set off.
        first + MARGIN - shortest
    });
    if !first.is_finite() {
        return None;
    }
    let near = ready.iter().filter_map(|it| {
        let preparation = preparation(it.facility);
        let is_near = |home: &usize| {
            let cost = costs.get(home);
            cost.is_some_and(|cost| cost + preparation <= first + MARGIN)
        };
        let homes: Vec<_> = it.homes.iter().copied().filter(is_near).collect();
        (!homes.is_empty()).then_some(Ready { homes, ..**it })
    });
    Some((near.collect(), first + MARGIN / 2.0))
}

/// The best offer of all of these. The finder has looked around the ends last.
fn compare(
    ends: &[usize],
    ready: &[Ready],
    preparation: impl Fn(usize) -> f64,
    finder: &mut Finder<impl Fn(usize) -> f64>,
) -> Option<Offer> {
    let mut ways = Vec::new();
    for from in ready {
        let preparation = preparation(from.facility);
        for &home in &from.homes {
            for &end in ends {
                if let Some(out) = finder.way_there(home, end) {
                    let cost = out.cost + preparation;
                    ways.push((from, cost, out, [home, end]));
                }
            }
        }
    }
    let network = finder.network();
    // Nearly always, the best one also gets back.
    while !ways.is_empty() {
        let mut best = 0;
        for (at, (from, cost, ..)) in ways.iter().enumerate() {
            let (best_from, best_cost, ..) = &ways[best];
            // Among equal ones, the first is taken: they come in the order of their names.
            let is_better = from.nearness < best_from.nearness
                || from.nearness == best_from.nearness && *cost < best_cost - TOLERANCE;
            if is_better {
                best = at;
            }
        }
        let (from, cost, out, [home, end]) = ways.remove(best);
        if let Some(back) = finder.way_anywhere(end, home) {
            return Some(Offer {
                nearness: from.nearness,
                facility: from.facility,
                cost,
                trip: Trip {
                    home: network.junctions()[home].cell,
                    destination: network.junctions()[end].cell,
                    way_out: network.cells_of(&out),
                    way_back: network.cells_of(&back),
                },
            });
        }
    }
    None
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

    /// The best offer after a look at all ways of everyone.
    fn everyone(
        ends: &[usize],
        ready: &[Ready],
        preparation: impl Fn(usize) -> f64,
        network: &Network,
        cost: impl Fn(usize) -> f64,
    ) -> Option<Offer> {
        let mut best: Option<Offer> = None;
        for from in ready {
            for (&home, &end) in from
                .homes
                .iter()
                .flat_map(|home| ends.iter().map(move |end| (home, end)))
            {
                let way = |from, to| network.cheapest_route(from, to, &cost);
                let (Some(out), Some(back)) = (way(home, end), way(end, home)) else {
                    continue;
                };
                let cost = out.cost + preparation(from.facility);
                let is_better = best.as_ref().is_none_or(|best| {
                    from.nearness < best.nearness
                        || from.nearness == best.nearness && cost < best.cost - TOLERANCE
                });
                if is_better {
                    let trip = Trip {
                        home: network.junctions()[home].cell,
                        destination: network.junctions()[end].cell,
                        way_out: network.cells_of(&out),
                        way_back: network.cells_of(&back),
                    };
                    best = Some(Offer {
                        nearness: from.nearness,
                        facility: from.facility,
                        cost,
                        trip,
                    });
                }
            }
        }
        best
    }

    #[test]
    fn the_nearest_vehicle_comes_as_if_everyone_were_asked() {
        use std::cell::Cell;

        use crate::roads::{RoadKind, Roads};
        use prism_world::random::SeededRandom;

        const SIDE: usize = 24;
        let mut random = SeededRandom::new(5);
        let mut below = |most: usize| (random.next_f64() * most as f64) as usize;
        let (mut found, mut others, mut nobody) = (0, 0, 0);
        let (mut looks_at_all, mut looks_at_near) = (0, 0);
        for round in 0..400 {
            let is_street = |cell: usize, gap: bool| {
                (cell % SIDE).is_multiple_of(3) && !gap || (cell / SIDE).is_multiple_of(4)
            };
            let cells = (0..SIDE * SIDE).map(|cell| {
                let gap = below(12) == 0;
                is_street(cell, gap).then_some(RoadKind::Local)
            });
            let network = Network::build(&Roads::from_cells(cells.collect()), SIDE);
            // Many ways are equally long in half of the cities, and some streets are closed.
            let costs: Vec<_> = (0..network.carriageways().len())
                .map(|_| match below(if round % 2 == 0 { 4 } else { 400 }) {
                    0 if below(3) == 0 => f64::INFINITY,
                    more => 2.0 + more as f64 * 0.7,
                })
                .collect();
            let looks = Cell::new(0_u64);
            let cost = |way: usize| {
                looks.set(looks.get() + 1);
                costs[way]
            };
            let junctions = network.junctions().len();
            let mut some =
                |most| -> Vec<_> { (0..=below(most)).map(|_| below(junctions)).collect() };
            let ends = some(3);
            let homes: Vec<_> = (0..12).map(|_| some(4)).collect();
            let nearness = [Nearness::Own, Nearness::Unknown, Nearness::Other];
            let ready: Vec<_> = homes
                .into_iter()
                .enumerate()
                .map(|(facility, homes)| Ready {
                    facility,
                    nearness: nearness[below(6).saturating_sub(3)],
                    homes,
                })
                .collect();
            let ready = &ready[..=below(12)];
            let preparation = |facility: usize| (facility % 3) as f64 * 5.0;
            let best = everyone(&ends, ready, preparation, &network, cost);
            looks_at_all += looks.replace(0);
            let mut finder = Finder::new(&network, cost, least_per_cell(&network, cost));
            looks.set(0);
            let offer = nearest_offer(&ends, ready, preparation, &mut finder);
            assert_eq!(offer, best, "round {round}");
            looks_at_near += looks.get();
            match offer {
                Some(offer) if offer.nearness == Nearness::Own => found += 1,
                Some(_) => others += 1,
                None => nobody += 1,
            }
        }
        assert!(
            found > 100 && others > 5 && nobody > 5,
            "{found} {others} {nobody}"
        );
        assert!(
            looks_at_near * 2 < looks_at_all,
            "{looks_at_near} of {looks_at_all}"
        );
    }
}
