//! Pictures that only this game has, on top of those that it shares with the TypeScript
//! reference: more buildings, and vehicles and people that turn smoothly.

use prism_city::building_types::Intensity::{self, High, Low, Medium};
use prism_city::zones::ZoneKind::{self, Commercial, Industrial, Residential};
use prism_domain::math::atan2;

use super::art::{Entry, Kind, Model, Picture, Sheet, visual_hash};
use super::look::{Dyes, of_person};
use super::street_life::Pose;

/// How many ways vehicles face, clockwise from the east.
pub const VEHICLE_ANGLES: usize = 16;
/// The same for people.
pub const PEOPLE_ANGLES: usize = 8;
/// Pictures of a step, or of a turn of the pedals.
pub const STRIDE: usize = 8;
/// How large vehicles are drawn. The scale of the map is that of its houses and streets, where
/// a cell is 16 meters wide.
pub const VEHICLE: f64 = 0.66;
/// The same for people. A little more than their true size, or nobody would find them.
pub const PERSON: f64 = 0.47;

/// The shapes of private cars.
pub const BODIES: [&str; 14] = [
    "hatchback",
    "sedan",
    "coupe",
    "estate",
    "suv",
    "crossover",
    "minivan",
    "pickup",
    "convertible",
    "sports",
    "city",
    "van",
    "jeep",
    "classic",
];

/// All other vehicles, two or three of each kind.
pub const FLEET: [(&str, Model); 21] = [
    ("delivery_van", Model::DeliveryVan),
    ("step_van", Model::DeliveryVan),
    ("box_truck", Model::BoxTruck),
    ("cooler_truck", Model::BoxTruck),
    ("flatbed", Model::BoxTruck),
    ("container_truck", Model::FreightTruck),
    ("tanker", Model::FreightTruck),
    ("curtain_truck", Model::FreightTruck),
    ("city_bus", Model::Bus),
    ("double_decker", Model::Bus),
    ("long_bus", Model::Brt),
    ("express_bus", Model::Brt),
    ("tram", Model::Tram),
    ("old_tram", Model::Tram),
    ("fire_engine", Model::FireEngine),
    ("ladder_truck", Model::FireEngine),
    ("patrol_car", Model::Police),
    ("patrol_suv", Model::Police),
    ("ambulance", Model::Ambulance),
    ("garbage_truck", Model::GarbageTruck),
    ("recycling_truck", Model::GarbageTruck),
];

/// What someone in the street looks like and does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Person {
    /// One of [`WALKERS`].
    Walking(usize),
    Cycling(usize),
    /// Goes around on a building site.
    Carrying,
    Hammering,
    Drilling,
}

pub const WALKERS: usize = 9;
pub const CYCLISTS: usize = 4;
const PEOPLE: usize = WALKERS + CYCLISTS + 3;

impl Person {
    pub const ALL: [Self; PEOPLE] = {
        let mut all = [Self::Carrying; PEOPLE];
        let mut at = 0;
        while at < WALKERS {
            all[at] = Self::Walking(at);
            at += 1;
        }
        while at < WALKERS + CYCLISTS {
            all[at] = Self::Cycling(at - WALKERS);
            at += 1;
        }
        all[at + 1] = Self::Hammering;
        all[at + 2] = Self::Drilling;
        all
    };

    fn number(self) -> usize {
        match self {
            Self::Walking(it) => it,
            Self::Cycling(it) => WALKERS + it,
            Self::Carrying => PEOPLE - 3,
            Self::Hammering => PEOPLE - 2,
            Self::Drilling => PEOPLE - 1,
        }
    }

    pub fn picture(self, pose: usize, angle: usize) -> Picture {
        let slot = (self.number() * STRIDE + pose % STRIDE) * PEOPLE_ANGLES;
        Picture {
            sheet: Sheet::People,
            slot: slot + angle % PEOPLE_ANGLES,
        }
    }
}

/// How long one of the pictures of a step is there, and of a turn of the pedals.
const STEP_MS: [f64; 2] = [64.0, 58.0];

/// Someone in the street, who always looks the same for the same name.
pub fn passerby(name: &str, pose: Pose, ms: f64, turn: usize) -> (Picture, Dyes) {
    let kind = visual_hash(&format!("person|{name}")) as usize;
    let person = if pose.is_cycling {
        Person::Cycling(kind % CYCLISTS)
    } else {
        Person::Walking(kind % WALKERS)
    };
    let step = if pose.is_moving {
        (ms / STEP_MS[usize::from(pose.is_cycling)]).floor() as usize + kind / 64 % STRIDE
    } else {
        0
    };
    let picture = person.picture(step, angle(pose.heading, turn, PEOPLE_ANGLES));
    (picture, of_person(name))
}

/// A private car.
pub fn car(body: usize, angle: usize) -> Picture {
    Picture {
        sheet: Sheet::Traffic,
        slot: body * VEHICLE_ANGLES + angle % VEHICLE_ANGLES,
    }
}

/// By the position in [`FLEET`].
pub fn of_fleet(vehicle: usize, angle: usize) -> Picture {
    Picture {
        sheet: Sheet::Fleet,
        slot: vehicle * VEHICLE_ANGLES + angle % VEHICLE_ANGLES,
    }
}

/// The nearest of `count` pictures all around for something that faces some way on the map.
pub fn angle((dx, dy): (f64, f64), turn: usize, count: usize) -> usize {
    let share = atan2(dy, dx) / std::f64::consts::TAU + turn as f64 / 4.0;
    (share * count as f64).round().rem_euclid(count as f64) as usize % count
}

/// Buildings of a kind that are on a sheet of their own, after those of others there.
struct More {
    sheet: Sheet,
    zone: ZoneKind,
    intensity: Intensity,
    name: &'static str,
    count: usize,
}

const fn more(
    sheet: Sheet,
    zone: ZoneKind,
    intensity: Intensity,
    name: &'static str,
    count: usize,
) -> More {
    More {
        sheet,
        zone,
        intensity,
        name,
        count,
    }
}

const MORE: [More; 9] = [
    more(Sheet::MoreHomes, Residential, Low, "more_house", 24),
    more(Sheet::MoreShops, Commercial, Low, "more_shop", 12),
    more(Sheet::MoreMidrise, Residential, Medium, "more_flats", 10),
    more(Sheet::MoreMidrise, Commercial, Medium, "more_store", 10),
    more(Sheet::MoreWorkshops, Industrial, Low, "more_workshop", 8),
    more(Sheet::MoreWorkshops, Industrial, Medium, "more_depot", 8),
    more(Sheet::MoreFactories, Industrial, High, "more_factory", 8),
    more(Sheet::MoreTowers, Residential, High, "more_tower", 10),
    more(Sheet::MoreOffices, Commercial, High, "more_office", 10),
];

/// How many pictures the sheets before one have on `MoreLots` and `MoreShades`. `None` for
/// sheets without more buildings.
pub fn first_lot(sheet: Sheet) -> Option<usize> {
    let position = MORE.iter().position(|it| it.sheet == sheet)?;
    Some(MORE[..position].iter().map(|it| it.count * 4).sum())
}

/// All of these pictures, and what they can be chosen for.
pub fn entries() -> Vec<(Option<Kind>, Entry)> {
    let mut all = Vec::new();
    let mut add = |kind: Option<Kind>, name: String, picture: Picture| {
        all.push((kind, Entry { name, picture }));
    };
    let mut before = Vec::new();
    for more in &MORE {
        let of_sheet = before.iter().filter(|&&(sheet, _)| sheet == more.sheet);
        let first: usize = of_sheet.map(|&(_, count)| count).sum();
        before.push((more.sheet, more.count));
        for design in 0..more.count {
            for side in 0..4 {
                let picture = Picture {
                    sheet: more.sheet,
                    slot: (first + design) * 4 + side,
                };
                let kind = Kind::Building(more.zone, more.intensity);
                let name = format!("{}_v{:02}_o{side}", more.name, design + 1);
                let below = [("lot", picture.lot()), ("shadow", picture.shadow())];
                for (what, picture) in below {
                    let picture = picture.expect("buildings have both");
                    add(None, format!("{what}_{name}"), picture);
                }
                add((side == 0).then_some(kind), name, picture);
            }
        }
    }
    for (body, name) in BODIES.into_iter().enumerate() {
        for angle in 0..VEHICLE_ANGLES {
            add(None, format!("car_{name}_o{angle}"), car(body, angle));
        }
    }
    for (vehicle, (name, _)) in FLEET.into_iter().enumerate() {
        for angle in 0..VEHICLE_ANGLES {
            let picture = of_fleet(vehicle, angle);
            add(None, format!("fleet_{name}_o{angle}"), picture);
        }
    }
    for person in Person::ALL {
        for pose in 0..STRIDE {
            for angle in 0..PEOPLE_ANGLES {
                let name = format!("person_{}_{pose}_o{angle}", person.number());
                add(None, name, person.picture(pose, angle));
            }
        }
    }
    all
}

/// The ones in the fleet that can stand for a kind of vehicle.
pub fn fleet_of(model: Model) -> impl Iterator<Item = usize> {
    let all = FLEET.into_iter().enumerate();
    all.filter_map(move |(at, (_, it))| (it == model).then_some(at))
}

/// How long the rear of a vehicle is behind its middle, in cells.
pub fn rear(picture: Picture) -> f64 {
    let vehicle = picture.slot / VEHICLE_ANGLES;
    if picture.sheet == Sheet::Traffic {
        return 0.2;
    }
    match FLEET[vehicle].1 {
        Model::Police => 0.2,
        Model::DeliveryVan | Model::Ambulance => 0.24,
        Model::BoxTruck | Model::GarbageTruck => 0.29,
        Model::FireEngine => 0.31,
        _ => 0.4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_show_the_side_that_they_face() {
        assert_eq!(angle((1.0, 0.0), 0, 16), 0);
        assert_eq!(angle((0.0, 1.0), 0, 16), 4);
        assert_eq!(angle((0.0, -1.0), 0, 8), 6);
        assert_eq!(angle((1.0, 1.0), 1, 16), 6);
        assert_eq!(angle((1.0, -0.01), 0, 16), 0);
    }

    #[test]
    fn no_two_pictures_share_a_place() {
        let mut all: Vec<_> = entries()
            .into_iter()
            .map(|(_, it)| (it.picture.sheet as u8, it.picture.slot))
            .collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }
}
