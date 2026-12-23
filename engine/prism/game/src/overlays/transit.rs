//! Lines and stops of public transport, from `TransitOverlayLayer.ts`.

use prism_city::city::City;
use prism_city::economy::names::Number;
use prism_city::transit::Line;
use prism_city::travel::journeys::DOOR_TICKS;
use prism_world::js_math::max;

use super::{Mark, Overlay, Place, known_share, percent};
use crate::inspect::transit::{onboard, reliability};
use crate::numbers::{fixed, plain};
use crate::panels::transit::mode_name;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitView {
    /// Lines show even when nobody asks for them.
    Plain,
    Routes,
    Access,
    Ridership,
    Crowding,
    Wait,
    Reliability,
    ModeShare,
    Accessibility,
}

/// Lines first, and then stops.
pub fn overlay(city: &City, view: TransitView) -> Overlay {
    let transit = city.transit();
    let marks = if view == TransitView::Access {
        let stops = transit.stops().values();
        stops.map(|stop| access(city, stop.cell)).collect()
    } else {
        let lines = transit.lines().iter();
        let lines = lines.map(|(&number, it)| line(city, view, number, it));
        let stops = transit.stops().iter();
        let stops = stops.map(|(&number, it)| stop(city, view, number, it.cell));
        lines.chain(stops).collect::<Vec<_>>()
    };
    Overlay {
        legend: legend(city, view, &marks),
        marks,
    }
}

fn access(city: &City, stop: usize) -> Mark {
    let roads = city.stop_roads(stop);
    let label = match roads.len() {
        0 => "No road link".to_owned(),
        1 => "1 road link".to_owned(),
        links => format!("{links} road links"),
    };
    Mark {
        value: roads.len() as f64,
        place: Place::Stop(stop, roads),
        label,
    }
}

fn line(city: &City, view: TransitView, number: Number, line: &Line) -> Mark {
    let (value, label) = match view {
        TransitView::Ridership => {
            let riders = line.ledger.completed_passenger_weight;
            (riders, fixed(riders, 0) + " riders")
        }
        TransitView::Crowding => {
            let vehicles = city.transit().vehicles().values();
            let vehicles = vehicles.filter(|it| it.line == number);
            let (people, seats) = vehicles.fold((0.0, 0), |(people, seats), it| {
                (people + onboard(it), seats + it.capacity)
            });
            let share = if seats == 0 {
                0.0
            } else {
                known_share(people / seats as f64)
            };
            (share, percent(share))
        }
        TransitView::Reliability => {
            let share = known_share(reliability(&line.ledger));
            (share, percent(share))
        }
        _ => (1.0, format!("{} · {}", line.name, mode_name(line.mode))),
    };
    Mark {
        place: Place::Line(number),
        value,
        label,
    }
}

fn stop(city: &City, view: TransitView, number: Number, cell: usize) -> Mark {
    // Added up over all lines at once, not by line as in the Inspector.
    let (mut weight, mut waited) = (0.0, 0.0);
    for cohort in city.transit().queues().at_stop(number).concat() {
        weight += cohort.weight;
        waited += city.tick.saturating_sub(cohort.waiting_since) as f64 * cohort.weight;
    }
    let (value, label) = if view == TransitView::Wait {
        let wait = if weight <= 0.0 { 0.0 } else { waited / weight };
        (wait, fixed(wait, 1) + " ticks")
    } else {
        (weight, fixed(weight, 0) + " waiting")
    };
    Mark {
        place: Place::Cell(cell),
        value,
        label,
    }
}

fn legend(city: &City, view: TransitView, marks: &[Mark]) -> String {
    let report = city.travel_report();
    let highest = |is_line: bool, least: f64| {
        let marks = marks.iter();
        let marks = marks.filter(|it| matches!(it.place, Place::Line(_)) == is_line);
        let highest = marks.fold(least, |highest, mark| max(highest, mark.value));
        plain(max(1.0, highest.ceil()))
    };
    match view {
        TransitView::Plain => "Transit overlay off.".to_owned(),
        TransitView::Routes => "Transit routes: schematic links between stops. Blue bus, teal BRT, amber tram, violet metro; thick lines are enabled.".to_owned(),
        TransitView::Access => format!(
            "Stop access: dashed road links cost {} walking ticks each. Amber = one link; teal = multiple; crossed red = none. This does not indicate line service or step-free access.",
            plain(DOOR_TICKS)
        ),
        TransitView::Ridership => format!(
            "Ridership: 0 → {} completed weighted riders per line.",
            highest(true, 0.0)
        ),
        TransitView::Crowding => {
            "Vehicle crowding: 0% empty (green) → 100% full (red).".to_owned()
        }
        TransitView::Wait => format!(
            "Passenger wait: 0 → {} ticks at stops; larger, redder markers mean longer waits.",
            highest(false, max(0.0, report.mean_wait_ticks))
        ),
        TransitView::Reliability => {
            "Line reliability: 0% severe delay (red) → 100% on time (green).".to_owned()
        }
        TransitView::ModeShare => format!(
            "Transit mode share: 0% → 100%; current {} (citywide; no map breakdown).",
            percent(known_share(report.transit_mode_share))
        ),
        TransitView::Accessibility => format!(
            "Person accessibility: 0% → 100%; current {} (citywide; no map breakdown).",
            percent(known_share(report.person_accessibility))
        ),
    }
}
