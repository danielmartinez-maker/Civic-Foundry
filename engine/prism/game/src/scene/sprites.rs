//! What stands and drives on the map, in the order in which it is drawn.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use prism_city::building_types::{Definition, Intensity};
use prism_city::buildings::LotBuilding;
use prism_city::city::City;
use prism_city::city::on_street::{Ahead, Fleet, OnStreet};
use prism_city::hotels::HotelKind;
use prism_city::obstructions::Severity;
use prism_city::renewables::Source;
use prism_city::roads::RoadKind;
use prism_city::services::ServiceKind;
use prism_city::signals::Control;
use prism_city::zones::ZoneKind;
use prism_domain::buildings::{Building, BuildingStatus, LotBuildingStatus};
use prism_domain::cadastre::id_order::{compare_ids, id_key};
use prism_domain::compat::city_save::SavedResponderKind;
use prism_domain::transit::TransitMode;
use prism_domain::world::types::Biome;

use super::art::{
    Catalog, Civic, Kind, Marker, Model, Picture, Plant, STYLES, Sheet, Stage, choose, road,
    stable_hash, vehicle, visual_hash,
};
use super::camera::{Lay, Point};
use super::extras::{self, Patch, Paving};
use super::garage::{Dress, Garage};
use super::look::{self, Dyes, Look, Shown};
use super::motion::{Beacon, crane_height};
use super::works::{Renovation, Work};

/// The block that is drawn where the picture of a building is missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Zone(ZoneKind),
    Construction,
    Civic,
    Utility,
    Park,
}

/// What is drawn while a picture is missing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StandIn {
    Nothing,
    Ground(Biome),
    Road(RoadKind),
    Block(Block, f64),
    /// A dot of some color and radius.
    Dot(u32, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sprite {
    /// Says what this is from one frame to the next.
    pub key: Rc<str>,
    pub picture: Picture,
    /// In cells.
    pub at: Point,
    pub stand_in: StandIn,
    /// Whether it waits to enter a junction.
    pub is_queued: bool,
    /// `None` for all that does not drive.
    pub ahead: Option<Ahead>,
    /// Which of the four sides a vehicle shows.
    pub side: usize,
    pub rig: Rig,
    /// Where a vehicle faces on the map.
    pub heading: (f64, f64),
    /// Whether a vehicle takes the lane at the curb of an avenue: all large ones and half of
    /// the cars.
    pub takes_outer_lane: bool,
    /// Only this game has looks that differ, and sites that go on without steps.
    pub look: Look,
    pub work: Option<Box<Work>>,
}

/// What moves or shines on top of a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rig {
    None,
    /// Of some height in pixels of the picture.
    Crane(f64),
    /// The lamps of a junction.
    Lamps,
    Beacon(Beacon),
}

impl Sprite {
    /// The same place with another picture, or nothing without one.
    pub fn with(&self, picture: Picture) -> Self {
        Self {
            look: self.look,
            work: self.work.clone(),
            ..Self::new(self.key.clone(), picture, self.at, StandIn::Nothing)
        }
    }

    /// What is there once all work is done.
    pub fn finished(&self) -> Picture {
        self.work.as_ref().map_or(self.picture, |it| it.finished)
    }

    pub fn shown(&self, at: Point) -> Shown {
        Shown::new(self.picture, at).looking(self.look)
    }

    fn new(key: impl Into<Rc<str>>, picture: Picture, at: Point, stand_in: StandIn) -> Self {
        Self {
            key: key.into(),
            picture,
            at,
            stand_in,
            is_queued: false,
            ahead: None,
            side: 0,
            rig: Rig::None,
            heading: (1.0, 0.0),
            takes_outer_lane: false,
            look: Look::PLAIN,
            work: None,
        }
    }
}

/// Whether it is in front of all that is not, and its name among those as deep in the picture.
pub(super) type Named = (bool, String, Sprite);

/// Puts those farther back first.
fn sort(sprites: &mut [Named], lay: Lay) {
    sprites.sort_by_cached_key(|(is_front, name, sprite)| {
        (*is_front, depth(sprite, lay), id_key(name))
    });
}

fn in_order(mut sprites: Vec<Named>, lay: Lay) -> Vec<Sprite> {
    sort(&mut sprites, lay);
    sprites.into_iter().map(|(.., sprite)| sprite).collect()
}

/// Whole cells and shares of them are never negative or without order.
fn depth(sprite: &Sprite, lay: Lay) -> Depth {
    let turned = lay.turned(sprite.at);
    Depth(turned.x + turned.y)
}

/// Which of two things with names is farther back, if neither has to be in front.
pub(super) fn compare(a: (&Sprite, &str), b: (&Sprite, &str), lay: Lay) -> Ordering {
    let by_depth = depth(a.0, lay).cmp(&depth(b.0, lay));
    by_depth.then_with(|| compare_ids(a.1, b.1))
}

/// Whether a thing is one of the [`Stand::markers`].
pub(super) fn is_marker(key: &str) -> bool {
    let prefixes = ["junction:", "crash:", ISLAND];
    prefixes.iter().any(|it| key.starts_with(it))
}

/// Of the names of trees on roundabouts.
const ISLAND: &str = "tree:roundabout:";

#[derive(Clone, Copy, Debug, PartialEq)]
struct Depth(f64);

impl Eq for Depth {}

impl Ord for Depth {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl PartialOrd for Depth {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The map as the camera looks at it, with the pictures for it.
#[derive(Clone, Copy)]
pub struct Stand<'a> {
    pub city: &'a City,
    pub art: &'a Catalog,
    /// How many quarters the map is turned.
    pub turn: usize,
}

/// Where buildings can have their street, and the side of them that faces south then. At a
/// corner, the first one counts.
const FRONTS: [((isize, isize), usize); 4] = [((0, 1), 0), ((1, 0), 3), ((0, -1), 2), ((-1, 0), 1)];
const BESIDE: [(isize, isize); 4] = [(0, 1), (0, -1), (1, 0), (-1, 0)];

impl Stand<'_> {
    pub fn lay(&self) -> Lay {
        let grid = &self.city.world.terrain().grid;
        Lay {
            width: grid.width,
            height: grid.height,
            turn: self.turn,
        }
    }

    fn position(&self, cell: usize) -> (usize, usize) {
        let width = self.lay().width;
        (cell % width, cell / width)
    }

    fn point(&self, cell: usize) -> Point {
        let (x, y) = self.position(cell);
        Point::new(x as f64, y as f64)
    }

    /// `x,y`, as in the names of things.
    fn place(&self, cell: usize) -> String {
        let (x, y) = self.position(cell);
        format!("{x},{y}")
    }

    /// The road in a cell next to another one.
    fn road_beside(&self, cell: usize, (dx, dy): (isize, isize)) -> Option<RoadKind> {
        let lay = self.lay();
        let (x, y) = self.position(cell);
        let x = x.checked_add_signed(dx).filter(|&x| x < lay.width)?;
        let y = y.checked_add_signed(dy).filter(|&y| y < lay.height)?;
        self.city.roads().cells()[y * lay.width + x]
    }

    /// Which cells around one have another kind of ground, one bit for each, clockwise from the
    /// north of the picture. What is off the map is the same.
    fn others(&self, cell: usize) -> u8 {
        const AROUND: [(isize, isize); 8] = [
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
        ];
        let (lay, biome) = (self.lay(), self.city.biome(cell));
        let (x, y) = self.position(cell);
        let is_other = |(dx, dy): (isize, isize)| {
            let x = x.checked_add_signed(dx).filter(|&x| x < lay.width);
            let y = y.checked_add_signed(dy).filter(|&y| y < lay.height);
            let beside = x.zip(y).map(|(x, y)| self.city.biome(y * lay.width + x));
            // Rocks may stand in the water.
            beside.is_some_and(|it| it != biome && (biome, it) != (Biome::Rock, Biome::Water))
        };
        let bits = AROUND.into_iter().enumerate();
        let bits = bits.filter(|&(_, step)| is_other(step));
        bits.map(|(at, _)| 1 << ((at + 2 * self.turn) % 8)).sum()
    }

    pub fn ground(&self) -> Vec<Sprite> {
        let count = self.lay().width * self.lay().height;
        let tile = |cell: usize| {
            let biome = self.city.biome(cell);
            let place = self.place(cell);
            // The shade below trees has soft edges there, and lies on grass.
            let shown = match biome {
                Biome::Forest if self.art.is_rich() => Biome::Grass,
                _ => biome,
            };
            let thing = format!("terrain:{}|{place}", super::art::ground_name(shown));
            let mut picture = self.art.pick(Kind::Ground(shown), &thing);
            if self.art.is_rich() && matches!(shown, Biome::Rock | Biome::Water) {
                let patch = Patch {
                    is_water: shown == Biome::Water,
                    others: self.others(cell),
                };
                picture = patch.picture(visual_hash(&thing) as usize / 16);
            }
            let key = format!("terrain:{place}");
            let sprite = Sprite::new(
                key.clone(),
                picture,
                self.point(cell),
                StandIn::Ground(biome),
            );
            (false, key, sprite)
        };
        in_order((0..count).map(tile).collect(), self.lay())
    }

    /// The roads that one leads to on each side of the picture, from the north to the west.
    fn arms(&self, cell: usize, kind: RoadKind) -> [Option<RoadKind>; 4] {
        let (lay, (x, y)) = (self.lay(), self.position(cell));
        // Roads lead on at the edges of the map.
        let sides = [
            ((0, -1), y == 0),
            ((1, 0), x + 1 == lay.width),
            ((0, 1), y + 1 == lay.height),
            ((-1, 0), x == 0),
        ];
        let mut arms = [None; 4];
        for (side, (way, is_edge)) in sides.into_iter().enumerate() {
            let beside = self.road_beside(cell, way);
            arms[(side + self.turn) % 4] = if is_edge { Some(kind) } else { beside };
        }
        arms
    }

    pub fn roads(&self) -> Vec<Sprite> {
        let lay = self.lay();
        let roads = self.city.roads().cells().iter().enumerate();
        let roads = roads.filter_map(|(cell, &kind)| Some((cell, kind?)));
        let sprites = roads.map(|(cell, kind)| {
            let (arms, open) = (self.arms(cell, kind), |arm: &Option<RoadKind>| {
                arm.is_some()
            });
            let mask = arms.iter().map(open).enumerate();
            let open = mask.fold(0, |mask, (side, is_open)| mask | u32::from(is_open) << side);
            let place = self.place(cell);
            let style = visual_hash(&format!("road|{place}")) as usize % STYLES;
            let key = format!("road:{place}");
            let picture = road(kind, open, style);
            let mut sprite =
                Sprite::new(key.clone(), picture, self.point(cell), StandIn::Road(kind));
            if self.art.is_rich() {
                sprite.look.tint = look::of_road(&key);
                let paving = Paving { kind, arms };
                sprite.picture = paving.picture(style).unwrap_or(picture);
            }
            (false, key, sprite)
        });
        in_order(sprites.collect(), lay)
    }

    /// Buildings, markers at junctions, trees and all else that stands on the ground.
    pub fn objects(&self) -> Vec<Sprite> {
        self.named_objects().into_iter().map(|it| it.2).collect()
    }

    pub(super) fn named_objects(&self) -> Vec<Named> {
        let built = self.buildings().chain(self.facilities());
        let built = built.chain(self.parks());
        let all = built.chain(self.markers()).chain(self.greenery());
        let mut all: Vec<_> = all.collect();
        sort(&mut all, self.lay());
        all
    }

    fn buildings(&self) -> impl Iterator<Item = Named> {
        let buildings = self.city.buildings().on_lots().iter();
        buildings.map(|(&cell, building)| {
            let name = format!("building:lot:{}", self.place(cell));
            let intensity = building.definition.intensity;
            let height = match intensity {
                Intensity::Low => 18.0,
                Intensity::Medium => 27.0,
                Intensity::High => 38.0,
            };
            let stage = self.stage(cell);
            let (picture, stand_in) = match stage {
                Some(stage) => (
                    self.art.pick(
                        Kind::Site(intensity, stage),
                        &format!("{name}|construction"),
                    ),
                    StandIn::Block(Block::Construction, height * 0.55),
                ),
                None => {
                    let zone = building.definition.zone;
                    let picture = self.finished(&name, building.definition);
                    (
                        picture.seen_from(self.visible_side(cell)),
                        StandIn::Block(Block::Zone(zone), height),
                    )
                }
            };
            let key = format!("building:{name}");
            let mut sprite = Sprite::new(key, picture, self.point(cell), stand_in);
            if let Some(height) = stage.and_then(|stage| crane_height(intensity, stage)) {
                sprite.rig = Rig::Crane(height);
            }
            if !self.art.is_rich() {
                return (stage.is_some(), name, sprite);
            }
            if stage.is_some() {
                sprite.work = Some(Box::new(self.work(cell, &name, building)));
            } else {
                sprite.look = Look::dyed(self.dyes(&name, picture));
            }
            (false, name, sprite)
        })
    }

    fn dyes(&self, name: &str, picture: Picture) -> Dyes {
        // Another design has other colors, but not another side.
        let thing = format!("{name}|{}|{}", picture.sheet.name(), picture.slot / 4);
        look::of_building(picture, &thing)
    }

    fn work(&self, cell: usize, name: &str, building: &LotBuilding) -> Work {
        let intensity = building.definition.intensity;
        let finished = self.finished(name, building.definition);
        let finished = finished.seen_from(self.visible_side(cell));
        let site = format!("{name}|construction");
        let stages = Stage::ALL.map(|stage| self.art.pick(Kind::Site(intensity, stage), &site));
        let [a, b, c, d] = stages.map(|it| self.art.height(it));
        Work {
            stages,
            finished,
            dyes: self.dyes(name, finished),
            start: building.construction_started_tick as f64,
            end: building.completion_tick as f64,
            has_crane: crane_height(intensity, Stage::Structure).is_some(),
            heights: [a, b, c, d, self.art.height(finished)],
        }
    }

    /// The cells of buildings that are renovated now, by the name of what stands there.
    pub fn renovations(&self) -> HashMap<String, Renovation> {
        let standing = self.city.buildings().standing();
        let is_renovated = |it: &Building| it.status == BuildingStatus::Renovation;
        if !self.art.is_rich() || !standing.iter().any(is_renovated) {
            return HashMap::new();
        }
        let by_cell = self.city.buildings().by_cell().into_iter();
        let renovations = by_cell.filter_map(|(cell, position)| {
            let building = &standing[position];
            let project = building
                .project
                .as_ref()
                .filter(|_| is_renovated(building))?;
            let renovation = Renovation {
                start: project.started_tick?,
                end: project.completion_tick?,
            };
            let name = format!("building:building:lot:{}", self.place(cell));
            Some((name, renovation))
        });
        renovations.collect()
    }

    /// The pictures of what is being built, once it is finished.
    pub fn coming(&self) -> impl Iterator<Item = Picture> {
        let buildings = self.city.buildings().on_lots().iter();
        let coming = buildings.filter(|(cell, _)| self.stage(**cell).is_some());
        coming.map(|(&cell, building)| {
            let name = format!("building:lot:{}", self.place(cell));
            self.finished(&name, building.definition)
        })
    }

    fn finished(&self, name: &str, definition: &Definition) -> Picture {
        let kind = Kind::Building(definition.zone, definition.intensity);
        self.art.pick(kind, &format!("{name}|{}", definition.id))
    }

    /// The side of a building that players see, so that its front stays at the street.
    fn visible_side(&self, cell: usize) -> usize {
        let mut fronts = FRONTS.iter();
        let front = fronts.find(|(side, _)| self.road_beside(cell, *side).is_some());
        (front.map_or(0, |&(_, side)| side) + self.turn) % 4
    }

    /// How far a building in a cell is. `None` once it is finished.
    pub fn stage(&self, cell: usize) -> Option<Stage> {
        let building = &self.city.buildings().on_lots()[&cell];
        if building.status == LotBuildingStatus::Occupied {
            return None;
        }
        let start = building.construction_started_tick as f64;
        let duration = f64::max(1.0, building.completion_tick as f64 - start);
        let progress = (self.city.tick as f64 - start) / duration;
        Some(Stage::at(progress.clamp(0.0, 1.0)))
    }

    fn facilities(&self) -> Vec<Named> {
        let mut all = Vec::new();
        let mut add = |prefix, name: &str, kind, cell, block, height| {
            let picture = self.art.pick(kind, name);
            let picture = picture.seen_from(self.visible_side(cell));
            let key = format!("{prefix}:{name}");
            let stand_in = StandIn::Block(block, height);
            let mut sprite = Sprite::new(key, picture, self.point(cell), stand_in);
            if self.art.is_rich() {
                sprite.look = Look::dyed(self.dyes(name, picture));
            }
            all.push((false, name.to_owned(), sprite));
        };
        for (cell, hotel) in self.city.hotels().list() {
            let height = match hotel.kind {
                HotelKind::Hotel => 27.0,
                HotelKind::GrandHotel => 38.0,
            };
            let kind = Kind::Hotel(hotel.kind);
            add("hotel", &self.place(cell), kind, cell, Block::Civic, height);
        }
        if let Some(it) = self.city.stadium() {
            let kind = if self.art.is_rich() {
                Kind::Stadium
            } else {
                Kind::Civic(Civic::Service(ServiceKind::ElementarySchool))
            };
            let cell = it.cell();
            add("stadium", &self.place(cell), kind, cell, Block::Civic, 24.0);
        }
        if let Some(it) = self.city.training().college() {
            let kind = if self.art.is_rich() {
                Kind::College
            } else {
                Kind::Civic(Civic::Service(ServiceKind::ElementarySchool))
            };
            let place = self.place(it.cell);
            add("college", &place, kind, it.cell, Block::Civic, 30.0);
        }
        for (cell, _) in self.city.libraries().list() {
            let kind = if self.art.is_rich() {
                Kind::Library
            } else {
                Kind::Civic(Civic::Service(ServiceKind::ElementarySchool))
            };
            let place = self.place(cell);
            add("library", &place, kind, cell, Block::Civic, 26.0);
        }
        for (cell, _) in self.city.shelters().list() {
            // It has no picture of its own yet.
            let kind = if self.art.is_rich() {
                Kind::Hotel(HotelKind::Hotel)
            } else {
                Kind::Civic(Civic::Service(ServiceKind::ElementarySchool))
            };
            let place = self.place(cell);
            add("shelter", &place, kind, cell, Block::Civic, 24.0);
        }
        for (cell, _) in self.city.childcare().list() {
            // It looks like a school.
            let kind = if self.art.is_rich() {
                Kind::Hotel(HotelKind::Hotel)
            } else {
                Kind::Civic(Civic::Service(ServiceKind::ElementarySchool))
            };
            let place = self.place(cell);
            add("childcare", &place, kind, cell, Block::Civic, 24.0);
        }
        for (cell, _) in self.city.funerals().list() {
            // They have no pictures of their own yet.
            let kind = if self.art.is_rich() {
                Kind::Library
            } else {
                Kind::Civic(Civic::Service(ServiceKind::ElementarySchool))
            };
            let place = self.place(cell);
            add("cemetery", &place, kind, cell, Block::Civic, 24.0);
        }
        for cell in self.city.heating().plants() {
            // It has no picture of its own yet.
            let kind = Kind::Utility(prism_city::utilities::UtilityKind::Power);
            let place = self.place(cell);
            add("heating", &place, kind, cell, Block::Utility, 25.0);
        }
        for service in self.city.services().list() {
            let kind = match service.definition.kind {
                // It has no picture of its own yet.
                ServiceKind::HighSchool if self.art.is_rich() => Kind::College,
                ServiceKind::HighSchool => {
                    Kind::Civic(Civic::Service(ServiceKind::ElementarySchool))
                }
                kind => Kind::Civic(Civic::Service(kind)),
            };
            add("civic", &service.id, kind, service.cell, Block::Civic, 30.0);
        }
        for plant in self.city.utilities().list() {
            let kind = match plant.source {
                Source::Wind if self.art.is_rich() => Kind::WindPark,
                Source::Sun if self.art.is_rich() => Kind::SolarPark,
                _ => Kind::Utility(plant.kind),
            };
            add("utility", &plant.id, kind, plant.cell, Block::Utility, 25.0);
        }
        for (number, depot) in self.city.transit().fleet().depots() {
            let name = format!("transit-depot:{number}");
            let kind = Kind::Civic(Civic::Depot(depot.kind));
            add("depot", &name, kind, depot.cell, Block::Civic, 28.0);
        }
        all
    }

    fn parks(&self) -> impl Iterator<Item = Named> {
        self.city.parks().list().map(|(cell, park)| {
            let name = format!("park:{}", self.place(cell));
            let kind = Kind::Park(park);
            let picture = self.art.pick(kind, &name);
            let stand_in = StandIn::Block(Block::Park, 4.0);
            let mut sprite = Sprite::new(name.clone(), picture, self.point(cell), stand_in);
            if self.art.is_rich() {
                sprite.look = Look {
                    size: look::kit_size(kind, 0),
                    ..Look::dyed(look::of_kit(&name))
                };
            }
            (false, name, sprite)
        })
    }

    /// Signals and signs at junctions, and crashes, which hide them.
    pub(super) fn markers(&self) -> Vec<Named> {
        let network = self.city.network();
        let crashes = self.city.crash_markers();
        let width = self.lay().width;
        let crash_cells: HashSet<_> = crashes.iter().map(|it| it.y * width + it.x).collect();
        let mut all = Vec::new();
        for (at, junction) in network.junctions().iter().enumerate() {
            let cell = junction.cell;
            if network.leaving(at).len() < 3 || crash_cells.contains(&cell) {
                continue;
            }
            let control = self.city.junctions().control(network, at);
            if control == Control::Roundabout {
                all.push(self.island_tree(cell));
                continue;
            }
            let key = format!("junction:{}", self.place(cell));
            let picture = self.art.pick(Kind::Marker(Marker::Control(control)), &key);
            let mut sprite = Sprite::new(key.clone(), picture, self.point(cell), StandIn::Nothing);
            if control == Control::Signal {
                sprite.rig = Rig::Lamps;
            }
            all.push((false, key, sprite));
        }
        for crash in crashes {
            let marker = match crash.severity {
                Severity::Minor => Marker::MinorCrash,
                _ => Marker::SevereCrash,
            };
            let picture = self.art.pick(Kind::Marker(marker), &crash.id);
            let at = Point::new(crash.x as f64, crash.y as f64);
            let key = format!("crash:{}", crash.id);
            let sprite = Sprite::new(key, picture, at, StandIn::Nothing);
            all.push((false, crash.id, sprite));
        }
        all
    }

    /// Trees in forests, and along roads trees, benches and picnic tables.
    fn greenery(&self) -> Vec<Named> {
        let city = self.city;
        let mut taken: HashSet<usize> = city.buildings().on_lots().keys().copied().collect();
        taken.extend(city.services().list().iter().map(|it| it.cell));
        taken.extend(city.utilities().list().iter().map(|it| it.cell));
        taken.extend(city.transit().fleet().depots().values().map(|it| it.cell));
        taken.extend(city.parks().list().map(|it| it.0));
        taken.extend(city.hotels().list().map(|it| it.0));
        taken.extend(city.stadium().map(|it| it.cell()));
        taken.extend(city.training().college().map(|it| it.cell));
        taken.extend(city.libraries().list().map(|it| it.0));
        taken.extend(city.shelters().list().map(|it| it.0));
        taken.extend(city.childcare().list().map(|it| it.0));
        taken.extend(city.funerals().list().map(|it| it.0));
        taken.extend(city.heating().plants());
        let forest = self.art.of(Kind::Plant(Plant::Large));
        let mut all = Vec::new();
        for (cell, road) in city.roads().cells().iter().enumerate() {
            if let Some(kind) = *road {
                all.extend(self.median_tree(cell, kind));
                continue;
            }
            if taken.contains(&cell) {
                continue;
            }
            let (prefix, family, pictures) = match city.biome(cell) {
                Biome::Forest => ("tree", "forest-tree", forest),
                Biome::Grass => match self.beside_road(cell) {
                    Some(it) => it,
                    None => continue,
                },
                Biome::Rock | Biome::Water => continue,
            };
            let place = self.place(cell);
            let picture = choose(pictures, &format!("{family}|{place}"));
            let key = format!("{prefix}:{place}");
            let mut sprite = Sprite::new(key.clone(), picture, self.point(cell), StandIn::Nothing);
            if self.art.is_rich() {
                sprite.look = if prefix == "tree" {
                    look::of_plant(&key)
                } else {
                    let kind = if prefix == "furniture" {
                        Kind::Furniture
                    } else {
                        Kind::Recreation
                    };
                    let number = pictures.iter().position(|&it| it == picture);
                    Look {
                        size: look::kit_size(kind, number.unwrap_or_default()),
                        ..Look::dyed(look::of_kit(&key))
                    }
                };
            }
            all.push((false, key, sprite));
        }
        all
    }

    /// What grows on the island of a roundabout.
    fn island_tree(&self, cell: usize) -> Named {
        let key = format!("{ISLAND}{}", self.place(cell));
        let picture = self.art.pick(Kind::Plant(Plant::Shrub), &key);
        let mut sprite = Sprite::new(key.clone(), picture, self.point(cell), StandIn::Nothing);
        if self.art.is_rich() {
            sprite.look = look::of_plant(&key);
        }
        (false, key, sprite)
    }

    /// A tree between the lanes of an avenue. Only this game has them.
    fn median_tree(&self, cell: usize, kind: RoadKind) -> Option<Named> {
        let arms = self.arms(cell, kind);
        let is_straight = Paving { kind, arms }.straight().is_some();
        let is_planted = self.art.is_rich() && is_straight && !self.city.is_bridge(cell);
        let (x, y) = self.position(cell);
        // Every other cell has one, so that crossings stay in view.
        if !is_planted || (x + y) % 2 == 1 {
            return None;
        }
        let key = format!("tree:median:{}", self.place(cell));
        let pictures = self.art.of(Kind::Plant(Plant::Young));
        let picture = choose(pictures, &format!("median|{key}"));
        let mut sprite = Sprite::new(key.clone(), picture, self.point(cell), StandIn::Nothing);
        sprite.look = look::of_plant(&key);
        Some((false, key, sprite))
    }

    /// What is on some of the free cells beside roads: the kind of thing, what its choice is
    /// named after, and what it can look like.
    fn beside_road(&self, cell: usize) -> Option<(&'static str, &'static str, &[Picture])> {
        let is_buildable = self.city.world.terrain().buildable[cell] != 0;
        let mut roads = BESIDE.iter();
        let mut roads = roads
            .by_ref()
            .filter_map(|&side| self.road_beside(cell, side));
        if !is_buildable || roads.next().is_none() {
            return None;
        }
        let plant = |plant| ("tree", "street-planting", self.art.of(Kind::Plant(plant)));
        match visual_hash(&format!("verge|{}", self.place(cell))) % 15 {
            0 => Some(plant(Plant::Young)),
            1 => Some(plant(Plant::Mature)),
            2 => Some(plant(Plant::Shrub)),
            3 => Some((
                "furniture",
                "street-furniture",
                self.art.of(Kind::Furniture),
            )),
            4 | 5 => {
                let is_calm = BESIDE.iter().any(|&side| {
                    let road = self.road_beside(cell, side);
                    matches!(road, Some(RoadKind::Local | RoadKind::Collector))
                });
                let is_free = self.city.zones().cells()[cell].is_none();
                (is_calm && is_free).then(|| {
                    let pictures = self.art.of(Kind::Recreation);
                    ("recreation", "recreation", pictures)
                })
            }
            _ => None,
        }
    }

    pub fn vehicles(&self) -> Vec<Sprite> {
        let all = self.parked(&mut Garage::default());
        all.into_iter().map(|(_, sprite)| sprite).collect()
    }

    /// The same with the place of each in a garage, which spares most of the work for those
    /// that were on the streets before. One garage must always get the same art.
    pub(super) fn parked(&self, garage: &mut Garage) -> Vec<(usize, Sprite)> {
        let vehicles = self.city.on_street();
        let places = garage.park(&vehicles, |it| self.dress(it));
        let lay = self.lay();
        // Those farther back come first.
        let depth = |it: &OnStreet| {
            let turned = lay.turned(Point::new(it.x, it.y));
            Depth(turned.x + turned.y)
        };
        let order = vehicles.iter().zip(&places).enumerate();
        let order = order.map(|(at, (it, &place))| (depth(it), garage.rank(place), at));
        let mut order: Vec<_> = order.collect();
        order.sort_unstable();
        let sprites = order.into_iter().filter_map(|(.., at)| {
            let place = places[at];
            Some((place, self.vehicle(&vehicles[at], garage.dress(place)?)))
        });
        sprites.collect()
    }

    fn model(vehicle: &OnStreet) -> Model {
        match &vehicle.fleet {
            Fleet::Private if stable_hash(&vehicle.name).is_multiple_of(3) => Model::Suv,
            Fleet::Private => Model::Sedan,
            Fleet::Service(kind, _) => match kind {
                SavedResponderKind::FireEngine => Model::FireEngine,
                SavedResponderKind::Ambulance => Model::Ambulance,
                SavedResponderKind::PatrolCar => Model::Police,
                SavedResponderKind::GarbageTruck => Model::GarbageTruck,
            },
            Fleet::Transit { mode, .. } => match mode {
                TransitMode::Bus => Model::Bus,
                TransitMode::Brt => Model::Brt,
                // The metro is never on the streets.
                TransitMode::Tram | TransitMode::Metro => Model::Tram,
            },
            Fleet::Freight { weight, .. } if *weight >= 4.0 => Model::FreightTruck,
            Fleet::Freight { weight, .. } if *weight >= 2.0 => Model::BoxTruck,
            Fleet::Freight { .. } => Model::DeliveryVan,
        }
    }

    /// All about a vehicle that stays the same while it drives.
    fn dress(&self, vehicle: &OnStreet) -> Dress {
        let name = &vehicle.name;
        let (prefix, look) = match &vehicle.fleet {
            Fleet::Private => ("traffic", name.to_string()),
            Fleet::Service(..) => ("service", name.to_string()),
            Fleet::Transit { line, .. } => ("transit", format!("line|{line}")),
            Fleet::Freight { sender, .. } => ("freight", format!("origin|{sender}")),
        };
        let model = Self::model(vehicle);
        let key = format!("{prefix}:{name}");
        let rich = self.art.is_rich().then(|| dressed(&key, model, &look));
        let is_car = rich.is_some_and(|(picture, _)| picture.sheet == Sheet::Traffic);
        Dress {
            model,
            style: visual_hash(&format!("vehicle|{look}")) as usize % STYLES,
            rich,
            takes_outer_lane: !is_car || visual_hash(&format!("lane|{key}")).is_multiple_of(2),
            key: key.into(),
        }
    }

    fn vehicle(&self, it: &OnStreet, dress: &Dress) -> Sprite {
        let stand_in = match &it.fleet {
            Fleet::Private if it.is_queued => StandIn::Dot(0xff_d166, 2.6),
            Fleet::Private => StandIn::Dot(0xf5_f5f4, 2.6),
            Fleet::Service(..) => StandIn::Dot(0x56_cfe1, 3.2),
            Fleet::Transit { .. } => StandIn::Dot(0x9b_8afb, 3.5),
            Fleet::Freight { .. } => StandIn::Dot(0xf0_a35e, 3.8),
        };
        let side = side_shown(it.heading, self.turn);
        let (picture, look) = dress.rich.unwrap_or_else(|| {
            let picture = vehicle(dress.model, dress.style, side);
            (picture, Look::PLAIN)
        });
        let rig = match it.fleet {
            Fleet::Service(kind, duty) => Beacon::of(kind, duty).map_or(Rig::None, Rig::Beacon),
            _ => Rig::None,
        };
        Sprite {
            is_queued: it.is_queued,
            ahead: it.ahead,
            side,
            heading: it.heading,
            look,
            rig,
            takes_outer_lane: dress.takes_outer_lane,
            ..Sprite::new(dress.key.clone(), picture, Point::new(it.x, it.y), stand_in)
        }
    }
}

/// The picture of a vehicle that faces east, and its paint. `owner` is who has all vehicles
/// that look alike.
fn dressed(key: &str, model: Model, owner: &str) -> (Picture, Look) {
    if matches!(model, Model::Sedan | Model::Suv) {
        let picture = extras::car(look::car_body(key), 0);
        return (picture, Look::dyed(look::of_car(key)));
    }
    let all: Vec<_> = extras::fleet_of(model).collect();
    let vehicle = all[visual_hash(&format!("fleet|{owner}")) as usize % all.len()];
    let dyes = look::of_fleet(vehicle, owner);
    (extras::of_fleet(vehicle, 0), Look::dyed(dyes))
}

/// Which side of itself something shows that faces some way.
pub(super) fn side_shown((dx, dy): (f64, f64), turn: usize) -> usize {
    let side = if dx.abs() >= dy.abs() {
        if dx >= 0.0 { 0 } else { 2 }
    } else if dy >= 0.0 {
        1
    } else {
        3
    };
    (side + turn) % 4
}
