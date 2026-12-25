//! Finds those who are on the streets.

use prism_city::city::City;
use prism_city::city::on_street::{Fleet, OnStreet};
use prism_city::economy::names::Number;
use prism_city::traffic::Purpose;
use prism_city::transit::Duty;
use prism_city::travel::StreetJourney;
use prism_domain::compat::city_save::{SavedDuty, SavedResponderKind};

use crate::numbers::{fixed, plain};
use crate::scene::street_life::{Party, Traveler};

/// Column and row.
pub type Cell = (usize, usize);

/// What players can look for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Car,
    Walk,
    Cycle,
    Bus,
    Freight,
    Service,
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::Car,
        Self::Walk,
        Self::Cycle,
        Self::Bus,
        Self::Freight,
        Self::Service,
    ];

    /// What the page calls it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Car => "car",
            Self::Walk => "walk",
            Self::Cycle => "cycle",
            Self::Bus => "bus",
            Self::Freight => "freight",
            Self::Service => "service",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Car => "Cars",
            Self::Walk => "Walking",
            Self::Cycle => "Cycling",
            Self::Bus => "Surface transit",
            Self::Freight => "Freight",
            Self::Service => "City services",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub cell: Cell,
    pub label: String,
    /// The number of the trip, for people on foot or bicycles.
    pub trip: Option<u64>,
}

/// The places where the roads of the city go on to others.
pub fn connections(city: &City) -> Vec<Cell> {
    let width = city.world.terrain().grid.width;
    let cells = city
        .economy()
        .gateways()
        .map(|(place, _)| place.cell(width));
    let open = cells.filter(|&cell| city.roads().cells()[cell].is_some());
    open.map(|cell| (cell % width, cell / width)).collect()
}

fn purpose_name(purpose: Purpose) -> &'static str {
    match purpose {
        Purpose::Commute => "commute",
        Purpose::Shopping => "shopping",
    }
}

fn nearest(vehicle: &OnStreet) -> Cell {
    (vehicle.x.round() as usize, vehicle.y.round() as usize)
}

/// Why someone goes to a cell.
pub(crate) fn errand(city: &City, purpose: Purpose, to: usize) -> &'static str {
    if city.parks().at(to).is_some() {
        // Nobody travels to a park for anything else.
        return "festival";
    }
    if city.stadium().is_some_and(|it| it.cell() == to) {
        return "match";
    }
    if city.training().college().is_some_and(|it| it.cell == to) {
        return "class";
    }
    if city.libraries().at(to).is_some() {
        return "library";
    }
    purpose_name(purpose)
}

/// The end of its street that a car is closer to.
fn junction_near(car: &OnStreet, width: usize) -> Cell {
    match car.ahead {
        Some(ahead) if ahead.ticks <= 0.0 => (ahead.cell % width, ahead.cell / width),
        _ => nearest(car),
    }
}

/// The journeys of those who are on the map now.
fn journeys<'a>(
    city: &'a City,
    travelers: &'a [(Party, Traveler)],
) -> impl Iterator<Item = (&'a StreetJourney, &'a Traveler)> {
    let known = city.street_journeys();
    travelers.iter().filter_map(move |(party, traveler)| {
        let journey = known.iter().find(|it| Party::of(it) == *party)?;
        Some((journey, traveler))
    })
}

fn transit_state(city: &City, name: &str) -> &'static str {
    let number = name.rsplit(':').next().and_then(|it| it.parse().ok());
    let vehicle = number.and_then(|it| city.transit().vehicles().get(&Number(it)));
    match vehicle.map(|it| &it.duty) {
        Some(Duty::Stopped { .. }) => "dwell",
        _ => "moving",
    }
}

fn transit_line<'a>(city: &'a City, name: &str) -> &'a str {
    let number = name.rsplit(':').next().and_then(|it| it.parse().ok());
    let line = number.and_then(|it| city.transit().lines().get(&Number(it)));
    line.map_or("", |it| it.name.as_str())
}

fn responder_name(kind: SavedResponderKind) -> &'static str {
    match kind {
        SavedResponderKind::FireEngine => "fire_engine",
        SavedResponderKind::PatrolCar => "patrol_car",
        SavedResponderKind::Ambulance => "ambulance",
        SavedResponderKind::GarbageTruck => "garbage_truck",
    }
}

fn duty_name(duty: SavedDuty) -> &'static str {
    match duty {
        SavedDuty::Idle => "idle",
        SavedDuty::Outbound => "outbound",
        SavedDuty::Servicing => "servicing",
        SavedDuty::Returning => "returning",
        SavedDuty::Recovering => "recovering",
        SavedDuty::Unavailable => "unavailable",
    }
}

/// All of a kind that are on their way. `travelers` are those that the map shows.
pub fn targets(city: &City, travelers: &[(Party, Traveler)], kind: Kind) -> Vec<Target> {
    let width = city.world.terrain().grid.width;
    if let Kind::Walk | Kind::Cycle = kind {
        let own = journeys(city, travelers);
        let own = own.filter(|(journey, _)| journey.is_cycling == (kind == Kind::Cycle));
        let target = |(journey, traveler): (&StreetJourney, &Traveler)| {
            let cell = *journey.cells.get(traveler.step)?;
            let purpose = errand(city, journey.purpose, journey.destination);
            let doing = traveler.doing.name();
            Some(Target {
                cell: (cell % width, cell / width),
                label: format!("{purpose} · {doing}"),
                trip: Some(journey.trip),
            })
        };
        return own.filter_map(target).collect();
    }
    let vehicles = city.on_street();
    let at = |vehicle: &OnStreet, label| Target {
        cell: nearest(vehicle),
        label,
        trip: None,
    };
    if kind == Kind::Car {
        let cars = vehicles.iter().filter(|it| it.fleet == Fleet::Private);
        // Both have the order in which the cars left.
        let cars = cars.zip(city.traffic().trips());
        let parks = city.parks().list();
        let parks: Vec<_> = parks.map(|it| city.address(it.0).building_id()).collect();
        let stadium = city.stadium();
        let stadium = stadium.map(|it| city.address(it.cell()).building_id());
        let college = city.training().college();
        let college = college.map(|it| city.address(it.cell).building_id());
        let libraries = city.libraries().list();
        let libraries = libraries.map(|it| city.address(it.0).building_id());
        let libraries: Vec<_> = libraries.collect();
        let target = |(car, trip): (&OnStreet, &prism_city::traffic::Trip)| {
            let purpose = if parks.contains(&trip.destination) {
                "festival"
            } else if stadium.as_ref() == Some(&trip.destination) {
                "match"
            } else if college.as_ref() == Some(&trip.destination) {
                "class"
            } else if libraries.contains(&trip.destination) {
                "library"
            } else {
                purpose_name(trip.purpose)
            };
            let status = if car.is_queued { "queued" } else { "moving" };
            Target {
                cell: junction_near(car, width),
                label: format!("Car · {purpose} · {status}"),
                trip: None,
            }
        };
        return cars.map(target).collect();
    }
    let target = |vehicle: &OnStreet| match (&vehicle.fleet, kind) {
        (Fleet::Transit { line, .. }, Kind::Bus) => {
            let state = transit_state(city, &vehicle.name);
            Some(at(
                vehicle,
                format!("{} · {state}", transit_line(city, line)),
            ))
        }
        (Fleet::Freight { .. }, Kind::Freight) => Some(at(vehicle, "Freight delivery".to_owned())),
        (&Fleet::Service(responder, duty), Kind::Service) => {
            let (name, duty) = (responder_name(responder), duty_name(duty));
            Some(at(vehicle, format!("{name} · {duty}")))
        }
        _ => None,
    };
    vehicles.iter().filter_map(target).collect()
}

/// Someone whom the Inspector lists for a street.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passerby {
    pub trip: u64,
    pub is_cycling: bool,
    /// What the list says.
    pub label: String,
    /// What the player reads after choosing them.
    pub detail: String,
}

impl Passerby {
    /// What the page calls them.
    pub fn key(&self) -> String {
        let mode = if self.is_cycling { "cycle" } else { "walk" };
        format!("person-trip:{}/{mode}", self.trip)
    }
}

/// Everyone whose way leads through a road cell.
pub fn passersby(city: &City, travelers: &[(Party, Traveler)], cell: usize) -> Vec<Passerby> {
    let all = journeys(city, travelers).filter(|(journey, _)| journey.cells.contains(&cell));
    let passerby = |(journey, traveler): (&StreetJourney, &Traveler)| {
        let mode = if journey.is_cycling { "Bike" } else { "Walk" };
        let [from, to] =
            [journey.origin, journey.destination].map(|it| city.address(it).building_id());
        // JavaScript rounds the text of the number once more.
        let weight = fixed(journey.weight, 2);
        let weight = weight.parse().map_or(weight, plain);
        Passerby {
            trip: journey.trip,
            is_cycling: journey.is_cycling,
            label: format!("{mode} - person-trip:{}", journey.trip),
            detail: format!(
                "{} · {from} → {to} · weight {weight} · {} · cell {}/{}",
                errand(city, journey.purpose, journey.destination),
                traveler.doing.name(),
                traveler.step + 1,
                journey.cells.len()
            ),
        }
    };
    all.map(passerby).collect()
}

/// Who has a key of `Passerby::key`.
pub fn party_of(key: &str) -> Option<Party> {
    let (trip, mode) = key.strip_prefix("person-trip:")?.split_once('/')?;
    Some(Party {
        trip: trip.parse().ok()?,
        is_cycling: mode == "cycle",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn those_who_walk_and_cycle_on_the_same_trip_are_told_apart() {
        let parties = [false, true].map(|is_cycling| {
            let passerby = Passerby {
                trip: 7,
                is_cycling,
                label: String::new(),
                detail: String::new(),
            };
            party_of(&passerby.key())
        });
        let party = |is_cycling| {
            Some(Party {
                trip: 7,
                is_cycling,
            })
        };
        assert_eq!(parties, [party(false), party(true)]);
        assert_eq!(party_of("trip:7/walk"), None);
    }
}
