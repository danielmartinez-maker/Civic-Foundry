//! Pictures on top of the first set: more buildings, and vehicles and people that turn smoothly.

use prism_city::building_types::Intensity::{self, High, Low, Medium};
pub use prism_city::roads::RoadKind;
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
    kind: Kind,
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
        kind: Kind::Building(zone, intensity),
        name,
        count,
    }
}

const MORE: [More; 14] = [
    more(Sheet::MoreHomes, Residential, Low, "more_house", 24),
    more(Sheet::MoreShops, Commercial, Low, "more_shop", 12),
    more(Sheet::MoreMidrise, Residential, Medium, "more_flats", 10),
    more(Sheet::MoreMidrise, Commercial, Medium, "more_store", 10),
    more(Sheet::MoreWorkshops, Industrial, Low, "more_workshop", 8),
    more(Sheet::MoreWorkshops, Industrial, Medium, "more_depot", 8),
    more(Sheet::MoreFactories, Industrial, High, "more_factory", 8),
    more(Sheet::MoreTowers, Residential, High, "more_tower", 10),
    more(Sheet::MoreOffices, Commercial, High, "more_office", 10),
    More {
        sheet: Sheet::Landmarks,
        kind: Kind::Stadium,
        name: "landmark_stadium",
        count: 1,
    },
    More {
        sheet: Sheet::Landmarks,
        kind: Kind::College,
        name: "landmark_college",
        count: 1,
    },
    More {
        sheet: Sheet::Landmarks,
        kind: Kind::Library,
        name: "landmark_library",
        count: 3,
    },
    More {
        sheet: Sheet::Landmarks,
        kind: Kind::WindPark,
        name: "landmark_wind_park",
        count: 2,
    },
    More {
        sheet: Sheet::Landmarks,
        kind: Kind::SolarPark,
        name: "landmark_solar_park",
        count: 2,
    },
];

/// How many pictures the sheets before one have on `MoreLots` and `MoreShades`. `None` for
/// sheets without more buildings.
pub fn first_lot(sheet: Sheet) -> Option<usize> {
    let position = MORE.iter().position(|it| it.sheet == sheet)?;
    Some(MORE[..position].iter().map(|it| it.count * 4).sum())
}

/// A road in a cell, and the roads that it leads to on each side, from the north to the west.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paving {
    pub kind: RoadKind,
    pub arms: [Option<RoadKind>; 4],
}

/// How often straight avenues differ.
const STRAIGHTS: usize = 5;
/// The avenues with each kind of road on each side.
const AVENUES: usize = 4 * 4 * 4 * 4;
/// The same for collector streets, which do not get narrower toward an avenue.
const COLLECTORS: usize = 3 * 3 * 3 * 3;
/// All of them, and then the straight avenues again in other styles.
const PAVINGS: usize = AVENUES + COLLECTORS + 2 * (STRAIGHTS - 1);

impl Paving {
    const KINDS: [RoadKind; 3] = [RoadKind::Local, RoadKind::Collector, RoadKind::Arterial];

    /// Its picture, if it looks different from all that the reference has. `style` is any
    /// number.
    pub fn picture(self, style: usize) -> Option<Picture> {
        let count = match self.kind {
            RoadKind::Local => return None,
            RoadKind::Collector if !self.arms.contains(&Some(RoadKind::Local)) => return None,
            RoadKind::Collector => 3,
            RoadKind::Arterial => 4,
        };
        let digit = |arm: Option<RoadKind>| {
            let kind = Self::KINDS.iter().position(|&it| Some(it) == arm);
            kind.map_or(0, |it| (it + 1).min(count - 1))
        };
        let code = self.arms.iter().rev();
        let code = code.fold(0, |code, &arm| code * count + digit(arm));
        let slot = if self.kind == RoadKind::Collector {
            AVENUES + code
        } else {
            match (self.straight(), style % STRAIGHTS) {
                (Some(way), style @ 1..) => {
                    AVENUES + COLLECTORS + way * (STRAIGHTS - 1) + style - 1
                }
                _ => code,
            }
        };
        Some(Picture {
            sheet: Sheet::Avenues,
            slot,
        })
    }

    /// What one of the pictures shows.
    pub fn shown(slot: usize) -> Self {
        const WIDE: Option<RoadKind> = Some(RoadKind::Arterial);
        let (kind, count, code) = if slot < AVENUES {
            (RoadKind::Arterial, 4, slot)
        } else if slot < AVENUES + COLLECTORS {
            (RoadKind::Collector, 3, slot - AVENUES)
        } else {
            let is_across = slot - AVENUES - COLLECTORS >= STRAIGHTS - 1;
            let arms = if is_across {
                [None, WIDE, None, WIDE]
            } else {
                [WIDE, None, WIDE, None]
            };
            let kind = RoadKind::Arterial;
            return Self { kind, arms };
        };
        let arms = [0, 1, 2, 3].map(|side| {
            let digit = code / count_to(count, side) % count;
            digit.checked_sub(1).map(|it| Self::KINDS[it])
        });
        Self { kind, arms }
    }

    /// Whether it is an avenue that goes straight on: 0 to the north and south, 1 to the east
    /// and west.
    pub fn straight(self) -> Option<usize> {
        const WIDE: Option<RoadKind> = Some(RoadKind::Arterial);
        match self.arms {
            _ if self.kind != RoadKind::Arterial => None,
            [WIDE, None, WIDE, None] => Some(0),
            [None, WIDE, None, WIDE] => Some(1),
            _ => None,
        }
    }
}

fn count_to(count: usize, side: usize) -> usize {
    (0..side).map(|_| count).product()
}

/// Water or rock in a cell, and which cells around it are different, one bit for each,
/// clockwise from the north.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patch {
    pub is_water: bool,
    pub others: u8,
}

/// How often each of them differs.
const PATCH_STYLES: usize = 4;

impl Patch {
    /// Corners do not matter beside a side that is different, as that is nearer.
    fn plain(self) -> u8 {
        let is_other = |at: usize| self.others & 1 << (at % 8) != 0;
        let counts =
            |&at: &usize| is_other(at) && (at % 2 == 0 || !is_other(at + 7) && !is_other(at + 1));
        (0..8).filter(counts).map(|at| 1 << at).sum()
    }

    /// All that differ, water first.
    fn all() -> impl Iterator<Item = Self> {
        let of = |is_water| {
            let all = (0..=u8::MAX).map(move |others| Self { is_water, others });
            all.filter(|it| it.plain() == it.others)
        };
        of(true).chain(of(false))
    }

    /// `style` is any number.
    pub fn picture(self, style: usize) -> Picture {
        let plain = Self {
            others: self.plain(),
            ..self
        };
        let position = Self::all().position(|it| it == plain);
        let position = position.expect("all of them are there");
        Picture {
            sheet: Sheet::Nature,
            slot: position * PATCH_STYLES + style % PATCH_STYLES,
        }
    }

    /// What one of the pictures shows, and its style.
    pub fn shown(slot: usize) -> (Self, usize) {
        let patch = Self::all().nth(slot / PATCH_STYLES);
        (patch.expect("a picture of the sheet"), slot % PATCH_STYLES)
    }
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
                let name = format!("{}_v{:02}_o{side}", more.name, design + 1);
                let below = [("lot", picture.lot()), ("shadow", picture.shadow())];
                for (what, picture) in below {
                    let picture = picture.expect("buildings have both");
                    add(None, format!("{what}_{name}"), picture);
                }
                add((side == 0).then_some(more.kind), name, picture);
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
    for slot in 0..PAVINGS {
        let picture = Picture {
            sheet: Sheet::Avenues,
            slot,
        };
        add(None, format!("avenue_{slot:03}"), picture);
    }
    for slot in 0..Patch::all().count() * PATCH_STYLES {
        let picture = Picture {
            sheet: Sheet::Nature,
            slot,
        };
        add(None, format!("nature_{slot:03}"), picture);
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
    fn pictures_show_the_roads_that_they_were_chosen_for() {
        for slot in 0..PAVINGS {
            let paving = Paving::shown(slot);
            let is_plain =
                paving.kind == RoadKind::Collector && !paving.arms.contains(&Some(RoadKind::Local));
            let pictures: Vec<_> = (0..STRAIGHTS).map(|style| paving.picture(style)).collect();
            assert_eq!(pictures.iter().all(Option::is_none), is_plain);
            let is_there = pictures.iter().flatten().any(|it| it.slot == slot);
            assert!(is_there || is_plain, "{slot}: {paving:?}");
        }
        let local = Paving {
            kind: RoadKind::Local,
            arms: [Some(RoadKind::Arterial); 4],
        };
        assert_eq!(local.picture(0), None);
    }

    #[test]
    fn water_and_rock_have_a_picture_for_all_that_can_be_around_them() {
        assert_eq!(Patch::all().count(), 2 * 47);
        for is_water in [false, true] {
            for others in 0..=u8::MAX {
                let patch = Patch { is_water, others };
                let (shown, style) = Patch::shown(patch.picture(7).slot);
                assert_eq!((shown.is_water, style), (is_water, 3));
                // Sides are the even bits.
                assert_eq!(shown.others & 0x55, others & 0x55);
                assert_eq!(shown.others & !others, 0);
            }
        }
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
