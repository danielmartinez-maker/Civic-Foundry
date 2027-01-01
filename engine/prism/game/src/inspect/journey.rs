//! How long it takes to get from one place to another, from `inspectStopJourney` and
//! `inspectParcelJourney`.

use prism_city::city::City;
use prism_city::city::insight::Cycling;
use prism_city::economy::names::StopNumber;
use prism_city::travel::journeys::Journey;

use crate::numbers::{fixed, plain};

const GENTLE_NOTE: &str = "Only street-to-stop slopes are checked. Other sidewalks and station interiors are not assessed.";
const INTERIOR_NOTE: &str = "Checks modeled street approaches and assessed station interiors. Unassessed interiors and other sidewalks are not certified step-free.";

fn fare(journey: &Journey) -> String {
    let changes = journey.rides.len().saturating_sub(1);
    let unit = if changes == 1 {
        "transfer"
    } else {
        "transfers"
    };
    format!("Fare: ${} · {changes} {unit}", fixed(journey.fare, 2))
}

/// Where to get on and off.
fn rides(city: &City, journey: &Journey) -> Vec<String> {
    let transit = city.transit();
    let width = city.world.terrain().grid.width;
    let place = |stop: StopNumber| {
        let cell = transit.stops()[&stop].cell;
        format!("({}, {})", cell % width, cell / width)
    };
    let rides = journey.rides.iter().flat_map(|ride| {
        let line = &transit.lines()[&ride.line].name;
        [
            format!("Board {line} at {}", place(ride.boarding)),
            format!("Get off at {}", place(ride.alighting)),
        ]
    });
    rides.collect()
}

/// What a journey between two stops would take now. `is_gentle` excludes modeled street
/// slopes and known interior barriers.
pub fn between_stops(city: &City, stops: [StopNumber; 2], is_gentle: bool) -> Vec<String> {
    let [from, to] = stops.map(|stop| city.transit().stops().get(&stop));
    let (Some(from), Some(to)) = (from, to) else {
        return vec!["Choose a different existing stop.".to_owned()];
    };
    if stops[0] == stops[1] {
        return vec!["Choose a different existing stop.".to_owned()];
    }
    let has_interiors = is_gentle && super::station_interior::has_assessed_interiors(city);
    let mut lines = if is_gentle && ![from, to].iter().all(|it| city.has_gentle_way(it.cell)) {
        vec!["No low-gradient street connection at one or both stops.".to_owned()]
    } else {
        match city.journey_between_stops(stops, is_gentle) {
            Some(journey) => between_connected_stops(city, &journey),
            None if has_interiors => {
                vec![
                    "No route between these stops without a modeled approach or interior barrier."
                        .to_owned(),
                ]
            }
            None if is_gentle => {
                vec!["No route between these stops using only low-gradient approaches.".to_owned()]
            }
            None => vec!["No route between these stops on the current network.".to_owned()],
        }
    };
    if is_gentle {
        let note = if has_interiors {
            INTERIOR_NOTE
        } else {
            GENTLE_NOTE
        };
        lines.push(note.to_owned());
    }
    lines
}

fn between_connected_stops(city: &City, journey: &Journey) -> Vec<String> {
    let walking = plain(journey.walking);
    if journey.rides.is_empty() {
        return vec![format!(
            "Walking connection only · {walking} ticks · no transit ride."
        )];
    }
    let waiting = fixed(journey.waiting, 1);
    let mut lines = vec![
        format!(
            "Estimate: {} ticks · {} ticks waiting · {} riding · {walking} walking",
            fixed(journey.ticks, 1),
            waiting.strip_suffix(".0").unwrap_or(&waiting),
            fixed(journey.riding, 1),
        ),
        fare(journey),
    ];
    if city.transit().integrated_fares() {
        lines.push("Connecting fare is estimated from expected waits; actual boarding determines the charge.".to_owned());
    }
    lines.extend(rides(city, journey));
    lines.push(format!(
        "Based on the network at tick {}, not a live arrival or capacity guarantee. Waits use half the scheduled headway.",
        city.tick
    ));
    lines
}

/// What a journey between two parcels would take now.
pub fn between_parcels(city: &City, parcels: [&str; 2]) -> Vec<String> {
    let only = |line: &str| vec![line.to_owned()];
    let [Some(from), Some(to)] = parcels.map(|id| city.parcels().get_parcel(id)) else {
        return only("Choose two existing parcels.");
    };
    if from.id == to.id {
        return only("Choose a different destination parcel.");
    }
    let [starts, ends] = [from, to].map(|parcel| city.doorsteps(parcel));
    if starts.is_empty() || ends.is_empty() {
        return only("A parcel has no road frontage connected to the current road network.");
    }
    let cycling = cycling(city.cycling_between(&starts, &ends));
    let Some(journey) = city.journey_between(&starts, &ends) else {
        let none =
            "No walking or transit route between these parcel frontages on the current network.";
        return vec![none.to_owned(), cycling];
    };
    let mut lines = vec![
        format!(
            "Estimate: {} ticks · {} walking · {} waiting · {} riding",
            fixed(journey.ticks, 1),
            plain(journey.walking),
            fixed(journey.waiting, 1),
            fixed(journey.riding, 1),
        ),
        fare(&journey),
    ];
    if city.transit().integrated_fares() {
        lines.push("Connecting fare is estimated from expected waits; actual boarding determines the charge.".to_owned());
    }
    lines.extend(rides(city, &journey));
    lines.extend([
        cycling,
        "Cycling is a shared-street estimate; dedicated lanes and road safety are not assessed.".to_owned(),
        "Frontage-to-frontage estimate; street walking is assumed and step-free access is not assessed.".to_owned(),
    ]);
    lines
}

fn cycling(way: Option<Cycling>) -> String {
    match way {
        None => "Cycling: no connected local or collector route between the frontages.".to_owned(),
        Some(way) if way.meters == 0.0 => {
            "Cycling: both parcels share an eligible road frontage.".to_owned()
        }
        Some(way) => format!(
            "Cycling: {} m · {} ticks on local and collector streets.",
            fixed(way.meters, 0),
            fixed(way.ticks, 1)
        ),
    }
}
