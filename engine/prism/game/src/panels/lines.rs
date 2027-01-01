//! Where players change lines of public transport.

use prism_city::city::City;
pub use prism_city::city::transit::LineService as Settings;
use prism_city::city::transit::TunnelRefusal;
use prism_city::digging::Ground;
use prism_city::economy::names::{LineNumber, StopNumber};
use prism_city::transit::{Line, Stop, StopsRefusal, modes};
use prism_domain::transit::StopKind;
use prism_world::js_math::round;

use super::escape;
use super::rows::money;
use super::transit::mode_name;
use crate::inspect::transit::{recovery, reliability, stop_name};
use crate::numbers::{fixed, plain, whole};

const HEADWAYS: [f64; 2] = [20.0, 600.0];
const FARES: [f64; 2] = [0.0, 20.0];
const MOST_VEHICLES: f64 = 50.0;

fn option(value: &str, label: &str) -> String {
    format!(r#"<option value="{value}">{label}</option>"#)
}

fn or_empty(options: String, label: &str) -> String {
    if options.is_empty() {
        option("", label)
    } else {
        options
    }
}

/// The lines that players can choose from.
pub fn choices(city: &City) -> String {
    let lines = city.transit().lines().iter();
    let options = lines.map(|(number, line)| {
        let label = format!("{} · {}", escape(&line.name), mode_name(line.mode));
        option(&number.to_string(), &label)
    });
    or_empty(options.collect(), "No lines")
}

/// The vehicles that players can choose from.
pub fn vehicles(city: &City) -> String {
    let transit = city.transit();
    let options = transit.vehicles().iter().map(|(number, vehicle)| {
        let name = number.to_string();
        let mode = mode_name(transit.lines()[&vehicle.line].mode);
        option(&name, &format!("{name} · {mode}"))
    });
    or_empty(options.collect(), "No active vehicles")
}

/// What the form for a line shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    /// Stops where the line can begin and end.
    pub ends: String,
    pub first: String,
    pub last: String,
    /// Stops that can be added.
    pub others: String,
    pub has_others: bool,
    /// Stops of the line.
    pub stops: String,
    pub can_set_route: bool,
    /// What is missing.
    pub help: &'static str,
    pub headway: String,
    pub fare: String,
    pub fleet: String,
    pub is_enabled: bool,
}

impl Form {
    pub fn of(city: &City, number: Option<LineNumber>) -> Self {
        let transit = city.transit();
        let line = number.and_then(|number| transit.lines().get(&number));
        let kind = line.map(|line| modes::mode(line.mode).stop);
        let fitting = transit.stops().iter();
        let fitting: Vec<_> = fitting.filter(|(_, it)| Some(it.kind) == kind).collect();
        let width = city.world.terrain().grid.width;
        let offer = |&(&number, stop): &(&StopNumber, &Stop)| {
            let kind = match stop.kind {
                StopKind::SurfaceStop => "surface_stop",
                StopKind::MetroStation => "metro_station",
            };
            let (x, y) = (stop.cell % width, stop.cell / width);
            let name = stop_name(number);
            option(&name, &format!("{name} · {kind} ({x},{y})"))
        };
        let route = line.map_or(&[][..], |line| &line.stops);
        let others = fitting.iter().filter(|(number, _)| !route.contains(number));
        let others: Vec<_> = others.map(offer).collect();
        let can_set_route = fitting.len() >= 2;

        let mut numbers = fitting.iter().map(|&(&number, _)| number);
        let first = route.first().copied().or(numbers.clone().next());
        let last = route.last().copied().filter(|&last| Some(last) != first);
        let last = last
            .or_else(|| numbers.clone().find(|&number| Some(number) != first))
            .or_else(|| numbers.next());
        let name = |stop: Option<StopNumber>| stop.map(stop_name).unwrap_or_default();

        let stops = route.iter().enumerate().map(|(at, &stop)| {
            let name = stop_name(stop);
            option(&name, &format!("{}. {name}", at + 1))
        });
        let help = match kind {
            None => "Create a line to choose stops.",
            Some(_) if can_set_route => "",
            Some(StopKind::MetroStation) => "Place at least two metro stations for this line.",
            Some(StopKind::SurfaceStop) => "Place at least two surface stops for this line.",
        };
        let [headway, fare, fleet] = line.map_or(["80", "2", "2"].map(str::to_owned), |line| {
            [
                line.headway.to_string(),
                plain(line.fare),
                line.ledger.fleet_limit.to_string(),
            ]
        });
        Self {
            ends: or_empty(fitting.iter().map(offer).collect(), "No compatible stops"),
            first: name(first),
            last: name(last),
            has_others: !others.is_empty(),
            others: or_empty(others.concat(), "No stops to append"),
            stops: or_empty(stops.collect(), "No route stops"),
            can_set_route,
            help,
            headway,
            fare,
            fleet,
            is_enabled: line.is_some_and(|line| line.is_enabled),
        }
    }

    /// One per line, in the order of the fields.
    pub fn lines(&self) -> String {
        [
            &self.ends,
            &self.first,
            &self.last,
            &self.others,
            &self.has_others.to_string(),
            &self.stops,
            &self.can_set_route.to_string(),
            self.help,
            &self.headway,
            &self.fare,
            &self.fleet,
            &self.is_enabled.to_string(),
        ]
        .join("\n")
    }
}

/// How a line does, and public transport in the whole city.
pub fn status(city: &City, number: Option<LineNumber>) -> String {
    let transit = city.transit();
    let line = number.and_then(|number| Some((number, transit.lines().get(&number)?)));
    let Some((number, line)) = line else {
        let count = transit.stops().len();
        return format!("No transit lines · {count} stops placed.");
    };
    let Line {
        ledger, schedule, ..
    } = line;
    let fleet = transit.fleet().report(number);
    let report = city.travel_report();
    let more = |is_so: bool, text: String| if is_so { text } else { String::new() };
    let contracted = more(
        fleet.on_contract > 0,
        format!(" ({} contracted)", fleet.on_contract),
    );
    let maintained = more(
        fleet.in_maintenance > 0,
        format!(" · {} in maintenance", fleet.in_maintenance),
    );
    let short = more(
        schedule.unit_shortfall > 0,
        format!(" · {} short: build a depot", schedule.unit_shortfall),
    );
    let left_behind = more(
        schedule.left_behind_weight > 0.0,
        format!(
            " · {} riders left behind",
            fixed(schedule.left_behind_weight, 0)
        ),
    );
    let percent = |share: f64| whole(share * 100.0);
    let spans = [
        format!(
            "{} · {} stops · {}/{} vehicles",
            mode_name(line.mode),
            line.stops.len(),
            transit.vehicles_on(number),
            ledger.fleet_limit
        ),
        format!(
            "Ridership {} · reliability {}% · recovery {}%",
            fixed(ledger.completed_passenger_weight, 0),
            percent(reliability(ledger)),
            percent(recovery(ledger))
        ),
        format!("Fleet {} units{contracted}{maintained}{short}", fleet.units),
        format!(
            "On time {}% · {} late · {} missed · {} bunched{left_behind}",
            percent(schedule.on_time_share()),
            schedule.late_departures,
            schedule.missed_slots,
            schedule.bunched_arrivals
        ),
        format!(
            "City transit share {}% · walk & cycle {}% · access {}% · wait {} ticks",
            percent(report.transit_mode_share),
            percent(report.active_mode_share),
            percent(report.person_accessibility),
            fixed(report.mean_wait_ticks, 1)
        ),
    ];
    let spans = spans.map(|text| format!("<span>{text}</span>"));
    format!("<strong>{}</strong>{}", escape(&line.name), spans.concat())
}

/// What the existing line records about actual timed transfer extensions.
pub fn connection_hold_status(line: Option<&Line>) -> String {
    let Some(line) = line else {
        return "Select a metro line.".to_owned();
    };
    if line.mode != prism_domain::transit::TransitMode::Metro {
        return "Timed connections need a metro receiving line.".to_owned();
    }
    let allocated = line.schedule.connection_hold_ticks;
    let limit = line.connection_hold_ticks;
    if limit == 0 {
        format!("Timed connections off · {allocated} extra ticks allocated previously.")
    } else {
        format!("Up to {limit} extra ticks per arrival · {allocated} extra ticks allocated.")
    }
}

/// Applies the typed edit, describing a refusal without changing the line.
pub fn apply_connection_hold(city: &mut City, line: LineNumber, ticks: u64) -> Result<(), String> {
    use prism_city::transit::ConnectionHoldRefusal::*;
    city.set_connection_hold(line, ticks).map_err(|why| {
        match why {
            NoLine => "Select an existing transit line.",
            InvalidTicks => "Choose 0, 5, 10 or 20 extra ticks.",
            MetroOnly => "Only metro receiving lines can hold for a timed connection.",
        }
        .to_owned()
    })
}

/// What players can set for a line.
/// Changes all settings of a line, or says why none.
pub fn apply(city: &mut City, number: LineNumber, settings: Settings) -> Result<(), String> {
    let line = city.transit().lines().get(&number).ok_or("unknown line")?;
    let Settings {
        headway,
        fare,
        fleet,
        is_enabled,
    } = settings;
    let is_whole = |value: f64| value.is_finite() && value.fract() == 0.0;
    let is_within = |value: f64, [least, most]: [f64; 2]| value >= least && value <= most;
    if !is_whole(headway) || !is_within(headway, HEADWAYS) {
        let [least, most] = HEADWAYS;
        return Err(format!(
            "Headway must be a whole number from {least} to {most} ticks."
        ));
    }
    let cents = fare * 100.0;
    if !is_within(fare, FARES) || (cents - round(cents)).abs() > 1e-9 {
        let [least, most] = FARES;
        return Err(format!(
            "Fare must be from ${least} to ${most}, to the nearest cent."
        ));
    }
    if !is_whole(fleet) || !is_within(fleet, [0.0, MOST_VEHICLES]) {
        return Err(format!(
            "Fleet must be a whole number from 0 to {MOST_VEHICLES}."
        ));
    }
    if is_enabled && line.stops.len() < 2 {
        return Err("line requires at least two compatible stops".to_owned());
    }
    city.set_line_service(number, settings);
    Ok(())
}

/// Why a metro line needs tunnels before it can run, and what they cost. `None` if it needs
/// none.
pub fn missing_tunnels(city: &City, line: LineNumber) -> Option<String> {
    let missing = city.transit().missing_tunnels(line, city.world.terrain())?;
    let between = missing.between.iter();
    let between: Vec<_> = between
        .map(|&[a, b]| format!("{} and {}", stop_name(a), stop_name(b)))
        .collect();
    let ground = missing.ground;
    Some(format!(
        "No train runs yet: tunnels are missing between {}. They are {} cells long and cost {}.{}",
        between.join(", "),
        ground.cells,
        money(ground.cost()),
        hard_ground(&ground)
    ))
}

/// Why digging costs more than usual.
fn hard_ground(ground: &Ground) -> String {
    let parts = [
        (ground.rock, "through rock"),
        (ground.wet, "through wet ground"),
        (ground.under_water, "below water"),
    ];
    let parts = parts.iter().filter(|it| it.0 > 0);
    let parts: Vec<_> = parts
        .map(|(cells, what)| format!("{cells} {what}"))
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(" That is more than usual: {}.", parts.join(", "))
    }
}

/// Returns what players read then.
pub fn dig_tunnels(city: &mut City, line: LineNumber) -> Result<String, String> {
    match city.dig_tunnels(line) {
        Ok(cost) => Ok(format!("Tunnels dug for {}.", money(cost))),
        Err(TunnelRefusal::Nothing) => Err("this line needs no tunnels".to_owned()),
        Err(TunnelRefusal::InsufficientFunds { cost }) => Err(format!(
            "insufficient funds: the tunnels cost {}",
            money(cost)
        )),
    }
}

/// Returns what players read then.
pub fn delete(city: &mut City, line: LineNumber) -> Result<String, String> {
    let known = city.transit().lines().get(&line);
    let name = known.map(|it| it.name.clone()).ok_or("unknown line")?;
    let walking = city.delete_line(line).unwrap_or_default();
    Ok(if walking > 0.0 {
        format!("{name} is gone. {} passengers walk now.", fixed(walking, 0))
    } else {
        format!("{name} is gone.")
    })
}

/// Lets a line go on to another stop.
pub fn append(city: &mut City, line: LineNumber, stop: StopNumber) -> Result<(), String> {
    let known = city.transit().lines().get(&line).ok_or("unknown line")?;
    if known.stops.contains(&stop) {
        return Err("stop already belongs to line".to_owned());
    }
    let stops = [known.stops.as_slice(), &[stop]].concat();
    set_stops(city, line, &stops)
}

/// Takes a stop out of a line.
pub fn remove(city: &mut City, line: LineNumber, stop: StopNumber) -> Result<(), String> {
    let known = city.transit().lines().get(&line).ok_or("unknown line")?;
    let mut stops = known.stops.clone();
    stops.retain(|&it| it != stop);
    if stops.len() < 2 {
        return Err("line requires at least two stops".to_owned());
    }
    set_stops(city, line, &stops)
}

pub fn set_stops(city: &mut City, number: LineNumber, stops: &[StopNumber]) -> Result<(), String> {
    let refusal = match city.set_line_stops(number, stops) {
        Ok(()) => return Ok(()),
        Err(refusal) => refusal,
    };
    let transit = city.transit();
    Err(match refusal {
        StopsRefusal::NoLine => "unknown line".to_owned(),
        StopsRefusal::TooFew => "line requires at least two stops".to_owned(),
        StopsRefusal::Twice => "duplicate stop in line".to_owned(),
        StopsRefusal::NoStop => {
            let mut stops = stops.iter();
            let unknown = stops.find(|stop| !transit.stops().contains_key(stop));
            let name = unknown.copied().map(stop_name).unwrap_or_default();
            format!("unknown stop: {name}")
        }
        StopsRefusal::WrongKind => {
            let mode = mode_name(transit.lines()[&number].mode);
            format!("incompatible stop type for {mode}")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_why_tunnels_are_dear() {
        let mut ground = Ground {
            cells: 9,
            ..Ground::default()
        };
        assert_eq!(hard_ground(&ground), "");
        ground.rock = 4;
        ground.under_water = 2;
        let text = " That is more than usual: 4 through rock, 2 below water.";
        assert_eq!(hard_ground(&ground), text);
    }
}
