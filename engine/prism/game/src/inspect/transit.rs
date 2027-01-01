//! Stops, depots, lines and vehicles of public transport.

use prism_city::city::City;
use prism_city::economy::names::{LineNumber, StopNumber, VehicleNumber};
use prism_city::transit::{Depot, Duty, Line, Stop, Unit, UnitState, Vehicle, modes};
use prism_domain::transit::{Direction, LineLedger, StopKind};
use prism_world::js_math::{clamp01, max};

use super::Inspection;
use crate::numbers::{fixed, plain, whole};
use crate::panels::transit::mode_name;

/// Vehicles whose doors are open that show by name.
const MOST_BOARDING: usize = 4;

pub fn stop_name(stop: StopNumber) -> String {
    stop.to_string()
}

fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Forward => "forward",
        Direction::Reverse => "reverse",
    }
}

pub fn onboard(vehicle: &Vehicle) -> f64 {
    let cohorts = vehicle.onboard.iter();
    cohorts.fold(0.0, |sum, cohort| sum + cohort.weight)
}

/// When the next vehicles of a line leave.
fn timetable(city: &City, number: LineNumber, line: &Line) -> Vec<String> {
    if !line.is_enabled {
        return vec!["Timetable: paused".to_owned()];
    }
    let slots = &line.schedule.pending_slots;
    let oldest = slots
        .front()
        .map_or_else(String::new, |tick| format!(" · oldest due at tick {tick}"));
    let transit = city.transit();
    let units = || transit.fleet().units().values();
    let count = |is_counted: fn(&Unit) -> bool| {
        let units = units().filter(|unit| unit.line == number);
        units.filter(|unit| is_counted(unit)).count()
    };
    let ready = count(Unit::can_leave);
    let readiness = if transit.vehicles_on(number) as u64 >= line.ledger.fleet_limit {
        "Fleet limit reached"
    } else if ready > 0 {
        "Ready for the next slot"
    } else if count(Unit::is_in_maintenance) > 0 {
        "No ready units; maintenance or a bay wait"
    } else if count(Unit::is_in_service) > 0 {
        "No ready units; assigned vehicles are in service"
    } else {
        "No dispatch-ready unit"
    };
    vec![
        format!(
            "Next scheduled dispatch: tick {}",
            line.ledger.next_dispatch_tick
        ),
        format!("Waiting slots: {}{oldest}", slots.len()),
        format!("Dispatch now: {readiness} · {ready} dispatch-ready"),
    ]
}

pub fn depot(city: &City, number: u64, depot: &Depot) -> Inspection {
    let transit = city.transit();
    let definition = modes::depot(depot.kind);
    let units = transit.fleet().units().iter();
    let mut units: Vec<_> = units
        .filter(|(_, unit)| unit.depot == Some(number))
        .map(|(&number, unit)| (VehicleNumber::new(number), unit))
        .collect();
    units.sort_by_key(|&(number, _)| number);
    let count = |is_counted: &dyn Fn(&Unit) -> bool| {
        let units = units.iter();
        units.filter(|(_, unit)| is_counted(unit)).count()
    };
    let waiting = count(&|unit| unit.state == UnitState::AwaitingBay);
    let condition = units
        .iter()
        .fold(0.0, |sum, (_, unit)| sum + unit.condition);

    let mut served: Vec<_> = units.iter().map(|(_, unit)| unit.line).collect();
    served.sort_unstable();
    served.dedup();
    let lines = || {
        let served = served.iter();
        served.filter_map(|&line| Some((line, transit.lines().get(&line)?)))
    };
    let mut names: Vec<_> = lines().map(|(_, line)| line.name.as_str()).collect();
    names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    names.dedup();

    let mut rows = vec![
        format!("ID: transit-depot:{number}"),
        format!("Stored units: {}/{}", units.len(), definition.storage),
        format!(
            "In service: {} · ready: {}",
            count(&Unit::is_in_service),
            count(&|unit| unit.state == UnitState::Ready)
        ),
        format!(
            "Maintenance bays: {}/{} busy{}",
            count(&|unit| unit.state == UnitState::Maintenance),
            definition.bays,
            if waiting > 0 {
                format!(" · {waiting} waiting for a bay")
            } else {
                String::new()
            }
        ),
        format!(
            "Mean fleet condition: {}%",
            if units.is_empty() {
                "100".to_owned()
            } else {
                whole(condition / units.len() as f64)
            }
        ),
        format!(
            "Lines served: {}",
            if names.is_empty() {
                "none yet".to_owned()
            } else {
                names.join(", ")
            }
        ),
    ];
    if !served.is_empty() {
        rows.push("Line dispatch (all depots and contract units)".to_owned());
    }
    for (number, line) in lines() {
        rows.push(format!("{}:", line.name));
        rows.extend(timetable(city, number, line));
    }
    Inspection {
        kind: "transit-depot",
        title: definition.label.to_owned(),
        lines: rows,
    }
}

/// People who wait at a stop.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Crowd {
    pub weight: f64,
    /// Times the ticks they have waited.
    pub waited: f64,
    changing: f64,
}

pub fn crowd(city: &City, stop: StopNumber) -> Crowd {
    let mut crowd = Crowd::default();
    for cohorts in city.transit().queues().at_stop(stop) {
        let sum = |value: &dyn Fn(&prism_city::transit::Cohort) -> f64| {
            cohorts.iter().fold(0.0, |sum, cohort| sum + value(cohort))
        };
        let waited = |since: u64| city.tick.saturating_sub(since) as f64;
        crowd.weight += sum(&|it| it.weight);
        crowd.waited += sum(&|it| waited(it.waiting_since) * it.weight);
        crowd.changing += sum(&|it| {
            if it.transfers.is_empty() {
                0.0
            } else {
                it.weight
            }
        });
    }
    crowd
}

/// Vehicles at a stop that people can board, those that leave first at the top.
fn boarding(city: &City, vehicles: &[(VehicleNumber, &Vehicle)]) -> Vec<String> {
    let mut open = Vec::new();
    for &(number, vehicle) in vehicles {
        let Duty::Stopped {
            is_serviced: true,
            wait,
        } = vehicle.duty
        else {
            continue;
        };
        let line = &city.transit().lines()[&vehicle.line];
        if line.is_enabled {
            open.push((wait + 1, number, line, vehicle.direction));
        }
    }
    open.sort_by_key(|&(ticks, number, ..)| (ticks, number));
    if open.is_empty() {
        return vec!["Boarding: no doors open".to_owned()];
    }
    let shown = open.iter().take(MOST_BOARDING);
    let mut rows: Vec<_> = shown
        .map(|&(ticks, _, line, direction)| {
            format!(
                "Boarding: {} · {} · closes in {ticks} {}",
                line.name,
                direction_name(direction),
                if ticks == 1 { "tick" } else { "ticks" }
            )
        })
        .collect();
    if open.len() > MOST_BOARDING {
        rows.push(format!(
            "Boarding: {} more vehicles",
            open.len() - MOST_BOARDING
        ));
    }
    rows
}

pub fn stop(city: &City, number: StopNumber, stop: Stop) -> Inspection {
    let transit = city.transit();
    let approaches = city.stop_approaches(stop.cell);
    let lines = transit.lines().values();
    let served = lines.filter(|line| line.stops.contains(&number));
    let served: Vec<_> = served.map(|line| line.name.as_str()).collect();
    let crowd = crowd(city, number);
    let vehicles = transit.vehicles().iter();
    let vehicles = vehicles.map(|(&number, vehicle)| (number, vehicle));
    let vehicles: Vec<_> = vehicles
        .filter(|(_, it)| {
            matches!(it.duty, Duty::Stopped { .. })
                && transit.lines()[&it.line].stops.get(it.stop) == Some(&number)
        })
        .collect();
    let onboard = vehicles.iter().fold(0.0, |sum, (_, it)| sum + onboard(it));
    let seats: u64 = vehicles.iter().map(|(_, it)| it.capacity).sum();

    let mut rows = vec![
        format!("ID: {}", stop_name(number)),
        format!(
            "Low-gradient approaches: {} of {} street connections (up to 8% grade).",
            approaches.gentle, approaches.all
        ),
        format!(
            "Lines: {}",
            if served.is_empty() {
                "none".to_owned()
            } else {
                served.join(", ")
            }
        ),
        format!("Waiting passengers: {}", fixed(crowd.weight, 1)),
        format!(
            "Average wait: {} ticks",
            if crowd.weight > 0.0 {
                fixed(crowd.waited / crowd.weight, 1)
            } else {
                "0.0".to_owned()
            }
        ),
        format!("Waiting transfers: {}", fixed(crowd.changing, 1)),
        format!("Vehicles at stop: {}", vehicles.len()),
    ];
    rows.extend(boarding(city, &vehicles));
    rows.extend([
        format!(
            "Shared boarding limit: {} passengers per tick",
            plain(modes::stop(stop.kind).boardings)
        ),
        format!(
            "Onboard load at stop: {} of {seats} seats",
            fixed(onboard, 1)
        ),
    ]);
    let title = match stop.kind {
        StopKind::MetroStation => "Metro station",
        StopKind::SurfaceStop => "Transit stop",
    };
    Inspection {
        kind: "transit-stop",
        title: title.to_owned(),
        lines: rows,
    }
}

/// The share of the time in service that was not lost to delays.
pub fn reliability(ledger: &LineLedger) -> f64 {
    if ledger.vehicle_ticks == 0 {
        1.0
    } else {
        clamp01(1.0 - ledger.delay_ticks / max(1.0, ledger.vehicle_ticks as f64))
    }
}

/// The share of its cost that a line earns.
pub fn recovery(ledger: &LineLedger) -> f64 {
    if ledger.operating_cost > 0.0 {
        ledger.fare_revenue / ledger.operating_cost
    } else if ledger.fare_revenue > 0.0 {
        1.0
    } else {
        0.0
    }
}

/// `None` if there is no such line.
pub fn line(city: &City, number: LineNumber) -> Option<Inspection> {
    let transit = city.transit();
    let line = transit.lines().get(&number)?;
    let ledger = &line.ledger;
    let stops: Vec<_> = line.stops.iter().copied().map(stop_name).collect();
    let mut rows = vec![
        format!("ID: {number}"),
        format!("Mode: {}", mode_name(line.mode)),
        format!(
            "Status: {}",
            if line.is_enabled {
                "enabled"
            } else {
                "disabled"
            }
        ),
        format!(
            "Stops: {} · {}",
            stops.len(),
            if stops.is_empty() {
                "none".to_owned()
            } else {
                stops.join(" → ")
            }
        ),
        format!("Headway: {} ticks", line.headway),
    ];
    rows.extend(timetable(city, number, line));
    if line.connection_hold_ticks > 0 || line.schedule.connection_hold_ticks > 0 {
        rows.push(crate::panels::lines::connection_hold_status(Some(line)));
    }
    rows.extend([
        format!("Fare: ${}", fixed(line.fare, 2)),
        format!(
            "Fleet: {} active / {} limit",
            transit.vehicles_on(number),
            ledger.fleet_limit
        ),
        format!("Ridership: {}", fixed(ledger.completed_passenger_weight, 1)),
        format!("Boardings: {}", fixed(ledger.boardings, 1)),
        format!("Reliability: {}%", whole(reliability(ledger) * 100.0)),
        format!("Delay: {} ticks", fixed(ledger.delay_ticks, 1)),
        format!("Operating cost: ${}", fixed(ledger.operating_cost, 2)),
        format!("Fare revenue: ${}", fixed(ledger.fare_revenue, 2)),
        format!("Cost recovery: {}%", whole(recovery(ledger) * 100.0)),
    ]);
    Some(Inspection {
        kind: "transit-line",
        title: line.name.clone(),
        lines: rows,
    })
}

/// `None` if there is no such vehicle.
pub fn vehicle(city: &City, number: VehicleNumber) -> Option<Inspection> {
    let transit = city.transit();
    let vehicle = transit.vehicles().get(&number)?;
    let line = &transit.lines()[&vehicle.line];
    let next = vehicle.next_stop().and_then(|next| line.stops.get(next));
    let next = next.or_else(|| line.stops.get(vehicle.stop));
    let state = match vehicle.duty {
        Duty::Stopped { .. } => "dwell",
        Duty::Driving { .. } | Duty::Tunnel(_) => "moving",
    };
    Some(Inspection {
        kind: "transit-vehicle",
        title: format!("{} vehicle", mode_name(line.mode).to_uppercase()),
        lines: vec![
            format!("ID: {number}"),
            format!("Line: {}", line.name),
            format!("State: {state}"),
            format!("Direction: {}", direction_name(vehicle.direction)),
            format!(
                "Load: {} / {}",
                fixed(onboard(vehicle), 1),
                vehicle.capacity
            ),
            format!("Delay: {} ticks", fixed(vehicle.delay, 1)),
            format!(
                "Next stop: {}",
                next.map_or_else(|| "terminus".to_owned(), |&stop| stop_name(stop))
            ),
        ],
    })
}

/// On-demand inspection; reading it never consumes a boarding slot.
pub fn terminal_capacity(city: &City, stop: StopNumber) -> Vec<String> {
    let Some(sample) = city.transit().boarding_capacity(stop) else {
        return Vec::new();
    };
    let (mut waiting, mut can, mut no_vehicle, mut seats, mut platform) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for lane in sample.lanes.values() {
        waiting += lane.waiting;
        can += lane.can_board;
        no_vehicle += lane.no_vehicle();
        seats += lane.seat_limited();
        platform += lane.platform_limited();
    }
    let n = |value| fixed(value, 1);
    let mut rows = vec![
        format!(
            "Boarding snapshot at tick {}. Only doors already open are counted; no new arrivals or transfers are assumed.",
            city.tick
        ),
        format!(
            "{} of {} waiting passengers can board. Shared stop limit: {} per tick.",
            n(can),
            n(waiting),
            n(sample.limit)
        ),
        format!(
            "Held: {} without a matching open vehicle; {} short of matching seats; {} limited by shared platform throughput.",
            n(no_vehicle),
            n(seats),
            n(platform)
        ),
    ];
    if no_vehicle > 0.0 {
        rows.push("Check that the affected line is running and a vehicle is boarding in the requested direction.".into());
    }
    if seats > 0.0 {
        rows.push(
            "Matching vehicles are here but lack seats. Check fleet capacity or headway.".into(),
        );
    }
    if platform > 0.0 {
        rows.push(format!(
            "With these same vehicles, an unrestricted platform could board {} more passengers.",
            n(platform)
        ));
    }
    // Show the most riders left waiting first; this display order never controls boarding.
    let mut ranked: Vec<_> = sample.lanes.iter().collect();
    ranked.sort_by(|(key_a, a), (key_b, b)| {
        (b.waiting - b.can_board)
            .total_cmp(&(a.waiting - a.can_board))
            .then_with(|| b.waiting.total_cmp(&a.waiting))
            .then_with(|| key_a.cmp(key_b))
    });
    for ((line, direction), lane) in ranked.into_iter().take(8) {
        rows.push(format!(
            "{} · {}: {} waiting, {} open vehicles, {} free seats, {} can board.",
            city.transit().lines()[line].name,
            direction_name(*direction),
            n(lane.waiting),
            lane.open_vehicles,
            n(lane.free_seats),
            n(lane.can_board)
        ));
    }
    if sample.lanes.len() > 8 {
        rows.push(format!(
            "{} additional line-directions included in totals.",
            sample.lanes.len() - 8
        ));
    }
    rows
}
