//! People on foot and on bicycles.

use std::collections::{BTreeMap, HashMap, HashSet};

use prism_city::city::City;
use prism_city::roads::RoadKind;
use prism_city::signals::{Control, SignalTiming};
use prism_city::travel::{CYCLE_TICKS, StreetJourney, WALK_TICKS};
use prism_domain::buildings::LotBuildingStatus;
use prism_domain::js_math::round;

use super::art::{OUTFITS, POSES, Picture, visual_hash, walker};
use super::camera::Point;
use super::sprites::{Sprite, side_shown};

/// How far from the middle of the road people walk and cycle, in cells.
const WALKWAY: f64 = 0.415;
const CYCLEWAY: f64 = 0.21;
/// On roads that are wider than local ones.
const WIDE_CYCLEWAY: f64 = 0.27;
/// The most cells that someone passes by before it starts again.
const LONGEST_BLOCK: usize = 6;
/// How far apart people who march walk, in cells.
const MARCH_WIDTH: f64 = 0.13;
/// So many show that people march, even if there are fewer or more.
const FEWEST_MARCHERS: usize = 9;
const MOST_MARCHERS: usize = 24;
/// How long it takes to appear and to vanish.
const FADE_MS: f64 = 350.0;

/// Someone who goes along a block to and fro, to make streets look busy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroll {
    pub is_cycling: bool,
    pub from: Point,
    /// One cell on.
    pub step: (f64, f64),
    /// In cells.
    pub length: f64,
    pub seed: u32,
}

/// Someone on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: Point,
    /// From 0 to 1.
    pub opacity: f64,
    pub picture: Picture,
    /// Where they face on the map.
    pub heading: (f64, f64),
    pub is_cycling: bool,
    pub is_moving: bool,
}

/// Strolls along all blocks without crossings where buildings are in use.
pub fn strolls(city: &City) -> Vec<Stroll> {
    let grid = city.world.terrain().grid;
    let (width, height) = (grid.width as isize, grid.height as isize);
    let cell = |x: isize, y: isize| {
        let is_inside = (0..width).contains(&x) && (0..height).contains(&y);
        is_inside.then_some((y * width + x) as usize)
    };
    let road = |x, y| city.roads().cells()[cell(x, y)?];
    let crashes = city.crash_markers();
    let trees = city.fallen_trees().into_iter().map(|it| it.cell);
    let trees = trees.chain(city.rubble());
    let trees = trees.chain(city.march_street().into_iter().flatten());
    let trees = trees.map(|cell| (cell as isize % width, cell as isize / width));
    let blocked: HashSet<_> = crashes
        .iter()
        .map(|it| (it.x as isize, it.y as isize))
        .chain(trees)
        .collect();
    let is_used = |x, y| {
        let building = cell(x, y).and_then(|cell| city.buildings().on_lots().get(&cell));
        building.is_some_and(|it| it.status == LotBuildingStatus::Occupied)
    };
    let mut all = marchers(city);
    if !(city.buildings().on_lots().values()).any(|it| it.status == LotBuildingStatus::Occupied) {
        return all;
    }
    for (dx, dy) in [(1, 0), (0, 1)] {
        let straight = |x: isize, y: isize| {
            let is_crossed = road(x - dy, y + dx).is_some() || road(x + dy, y - dx).is_some();
            let is_open = !blocked.contains(&(x, y)) && !is_crossed;
            road(x, y).filter(|_| is_open)
        };
        for y in 0..height {
            for x in 0..width {
                let Some(kind) = straight(x, y).filter(|&kind| kind != RoadKind::Arterial) else {
                    continue;
                };
                if straight(x - dx, y - dy) == Some(kind) {
                    continue;
                }
                let mut count = 1;
                while straight(x + dx * count, y + dy * count) == Some(kind) {
                    count += 1;
                }
                let mut start = 0;
                while start < count - 1 {
                    // No block is a single cell.
                    let left = (count - start) as usize;
                    let length = if left == LONGEST_BLOCK + 1 {
                        LONGEST_BLOCK - 1
                    } else {
                        left.min(LONGEST_BLOCK)
                    } as isize;
                    let (x, y) = (x + dx * start, y + dy * start);
                    start += length;
                    let has_buildings = |side: isize| {
                        let mut cells =
                            (0..length).map(|i| (x + i * dx - side * dy, y + i * dy + side * dx));
                        cells.any(|(x, y)| is_used(x, y))
                    };
                    let sides = [1, -1].into_iter().filter(|&side| has_buildings(side));
                    let block = Block {
                        at: (x, y),
                        step: (dx, dy),
                        length,
                        kind,
                    };
                    all.extend(block.strolls(&sides.collect::<Vec<_>>()));
                }
            }
        }
    }
    all
}

/// People who walk up and down the street that they close.
fn marchers(city: &City) -> Vec<Stroll> {
    let march = city.protests().march().zip(city.march_street());
    let Some((march, ends)) = march else {
        return Vec::new();
    };
    let width = city.world.terrain().grid.width;
    let [from, to] = ends.map(|cell| ((cell % width) as f64, (cell / width) as f64));
    let step = (to.0 - from.0, to.1 - from.1);
    let count = (march.people as usize).clamp(FEWEST_MARCHERS, MOST_MARCHERS);
    let stroll = |number: usize| {
        let seed = visual_hash(&format!("march|{}|{number}", march.until));
        // Rows of three, all over the road.
        let aside = MARCH_WIDTH * ((number % 3) as f64 - 1.0);
        let start = if number.is_multiple_of(2) { from } else { to };
        let direction = if number.is_multiple_of(2) { 1.0 } else { -1.0 };
        Stroll {
            is_cycling: false,
            from: Point::new(start.0 - step.1 * aside, start.1 + step.0 * aside),
            step: (step.0 * direction, step.1 * direction),
            length: 1.0,
            seed,
        }
    };
    (0..count).map(stroll).collect()
}

struct Block {
    at: (isize, isize),
    step: (isize, isize),
    length: isize,
    kind: RoadKind,
}

impl Block {
    /// People for the sides with buildings, 1 or -1.
    fn strolls(&self, sides: &[isize]) -> Vec<Stroll> {
        let Self {
            at: (x, y),
            step: (dx, dy),
            length,
            kind,
        } = *self;
        let seed = visual_hash(&format!("frontage|{x},{y}|{dx}"));
        let stroll = |is_cycling: bool, side: isize, direction: isize, offset: f64| {
            let first = if direction == 1 { 0 } else { length - 1 };
            let mode = if is_cycling { "cycle" } else { "walk" };
            Stroll {
                is_cycling,
                from: Point::new(
                    (x + dx * first) as f64 - (dy * side) as f64 * offset,
                    (y + dy * first) as f64 + (dx * side) as f64 * offset,
                ),
                step: ((dx * direction) as f64, (dy * direction) as f64),
                length: (length - 1) as f64,
                seed: visual_hash(&format!("{seed}|{mode}|{side}")),
            }
        };
        if sides.is_empty() {
            return Vec::new();
        }
        let direction = |side: isize| if seed % 2 == 1 { side } else { -side };
        let walkers = sides.iter();
        let walkers = walkers.map(|&side| stroll(false, side, direction(side), WALKWAY));
        let mut all: Vec<_> = walkers.collect();
        if length >= 3 {
            let side = if seed & 2 == 0 { -1 } else { 1 };
            let offset = if kind == RoadKind::Local {
                CYCLEWAY
            } else {
                WIDE_CYCLEWAY
            };
            all.push(stroll(true, side, side, offset));
        }
        all
    }
}

impl Stroll {
    /// Where they are after some time, on a map turned by some quarters.
    pub fn pose(&self, ms: f64, turn: usize) -> Pose {
        let (cell_ms, pose_ms) = if self.is_cycling {
            (1450.0, 70.0)
        } else {
            (5200.0, 92.0)
        };
        let duration = self.length * cell_ms;
        let time = (ms + f64::from(self.seed) % duration) % duration;
        let progress = time / duration;
        let pose = (time / pose_ms).floor() as usize % POSES;
        let outfit = self.seed as usize % OUTFITS;
        let side = side_shown(self.step, turn);
        Pose {
            at: Point::new(
                self.from.x + self.step.0 * self.length * progress,
                self.from.y + self.step.1 * self.length * progress,
            ),
            opacity: f64::min(1.0, f64::min(time / FADE_MS, (duration - time) / FADE_MS)),
            picture: walker(self.is_cycling, outfit, pose, side),
            heading: self.step,
            is_cycling: self.is_cycling,
            is_moving: true,
        }
    }
}

/// How long people wait at a junction before they cross one of its streets.
fn wait_to_cross(control: Option<JunctionControl>, is_horizontal: bool, at: f64) -> f64 {
    match control {
        None => 0.0,
        Some(JunctionControl::Stop | JunctionControl::Roundabout) => 3.0,
        Some(JunctionControl::Signal(timing)) => timing.wait_to_cross(is_horizontal, at),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JunctionControl {
    Stop,
    Roundabout,
    Signal(SignalTiming),
}

/// Which lamps for traffic that goes straight on are green, as the camera sees them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamps {
    Horizontal,
    Vertical,
    AllRed,
}

impl Lamps {
    pub fn at(timing: SignalTiming, tick: u64, turn: usize) -> Self {
        let is_upright = turn.is_multiple_of(2);
        let is_green = |is_horizontal| timing.wait_to_cross(is_horizontal, tick as f64) == 0.0;
        if is_green(is_upright) {
            Self::Horizontal
        } else if is_green(!is_upright) {
            Self::Vertical
        } else {
            Self::AllRed
        }
    }
}

/// How junctions with at least three streets work, by cell.
pub fn controls(city: &City) -> BTreeMap<usize, JunctionControl> {
    let network = city.network();
    let junctions = network.junctions().iter().enumerate();
    let junctions = junctions.filter(|&(at, _)| network.leaving(at).len() >= 3);
    let control = |(at, junction): (usize, &prism_city::network::Junction)| {
        let control = match city.junctions().control(network, at) {
            Control::Stop => JunctionControl::Stop,
            Control::Roundabout => JunctionControl::Roundabout,
            Control::Signal => JunctionControl::Signal(city.junctions().timing(junction.cell)),
        };
        (junction.cell, control)
    };
    junctions.map(control).collect()
}

/// When vehicles get to junctions, by cell. Never at cells that are infinite or missing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arrivals(Vec<f64>);

impl Arrivals {
    /// Cars let people cross at the junctions in `crossed`.
    pub fn of<'a>(
        vehicles: impl IntoIterator<Item = &'a Sprite>,
        width: usize,
        crossed: &HashSet<usize>,
    ) -> Self {
        let mut all = Vec::new();
        let mut arrive = |cell: usize, ticks: f64| {
            if cell >= all.len() {
                all.resize(cell + 1, f64::INFINITY);
            }
            all[cell] = ticks.min(all[cell]);
        };
        for vehicle in vehicles {
            let (x, y) = (round(vehicle.at.x) as usize, round(vehicle.at.y) as usize);
            arrive(y * width + x, 0.0);
            let Some(ahead) = vehicle.ahead else { continue };
            if vehicle.key.starts_with("traffic:") && crossed.contains(&ahead.cell) {
                continue;
            }
            arrive(ahead.cell, ahead.ticks);
        }
        Self(all)
    }

    /// Whether a vehicle comes to a junction within some ticks.
    fn within(&self, cell: usize, ticks: f64) -> bool {
        self.0.get(cell).is_some_and(|&first| first <= ticks)
    }
}

/// What someone on a journey does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Moving,
    Crossing,
    Waiting,
    WaitingForTraffic,
}

impl Doing {
    pub fn name(self) -> &'static str {
        match self {
            Self::Moving => "moving",
            Self::Crossing => "crossing",
            Self::Waiting => "waiting",
            Self::WaitingForTraffic => "waiting for traffic",
        }
    }
}

/// Where someone on a journey is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Traveler {
    pub pose: Pose,
    /// The position in the cells of the journey.
    pub step: usize,
    pub doing: Doing,
}

/// When someone went onto each junction of a journey, by step. `None` while they are still
/// at the kerb. Without it, vehicles that come later could send them back there.
pub type Admissions = HashMap<usize, Option<f64>>;

/// What people on journeys heed.
pub struct Streets<'a> {
    pub width: usize,
    pub is_open: &'a dyn Fn(usize) -> bool,
    pub controls: &'a BTreeMap<usize, JunctionControl>,
    pub arrivals: &'a Arrivals,
    pub tick: u64,
    /// How many quarters the map is turned.
    pub turn: usize,
}

impl Streets<'_> {
    /// Nobody before the journey starts, after it ends, or if its way is not open.
    pub fn find(&self, journey: &StreetJourney, admissions: &mut Admissions) -> Option<Traveler> {
        let cells = &journey.cells;
        let is_open = cells.iter().all(|&cell| (self.is_open)(cell));
        if self.tick < journey.departed || cells.len() < 2 || !is_open {
            return None;
        }
        let tick = self.tick as f64;
        let ticks = if journey.is_cycling {
            CYCLE_TICKS
        } else {
            WALK_TICKS
        } as f64;
        let point = |step: usize| {
            let cell = cells.get(step)?;
            Some(((cell % self.width) as f64, (cell / self.width) as f64))
        };
        let mut at = journey.departed as f64;
        for (step, cell) in cells.iter().enumerate() {
            let here = point(step)?;
            let before = step.checked_sub(1).and_then(point);
            let after = point(step + 1);
            let came = before.map(|it| (here.0 - it.0, here.1 - it.1));
            let goes = after.map(|it| (it.0 - here.0, it.1 - here.1));
            let (came, goes) = (came.or(goes)?, goes.or(came)?);
            let is_step = |(x, y): (f64, f64)| x.abs() + y.abs() == 1.0;
            if !is_step(came) || !is_step(goes) {
                return None;
            }
            let is_within = before.is_some() && after.is_some();
            let control = self.controls.get(cell).copied();
            let control = control.filter(|_| is_within);
            let duration = if is_within { ticks } else { ticks / 2.0 };
            let is_horizontal = came.0 != 0.0;
            let mut enter = at + wait_to_cross(control, is_horizontal, at);
            let mut is_yielding = false;
            if control.is_some() {
                let admitted = admissions.get(&step).copied();
                if let Some(Some(admitted)) = admitted {
                    enter = admitted;
                } else if tick >= enter && (admitted.is_some() || tick < enter + duration) {
                    let is_busy = self.arrivals.within(*cell, duration);
                    if admitted.is_some() || is_busy {
                        // Who is at a stop has already looked out for traffic.
                        enter = match control {
                            Some(JunctionControl::Stop | JunctionControl::Roundabout) => tick,
                            _ => tick + wait_to_cross(control, is_horizontal, tick),
                        };
                        is_yielding = enter == tick && is_busy;
                        if is_yielding {
                            enter += 1.0;
                        }
                    }
                    admissions.insert(step, (enter <= tick).then_some(enter));
                }
            }
            if tick >= enter + duration {
                at = enter + duration;
                continue;
            }
            let is_waiting = tick < enter;
            let share = f64::max(0.0, (tick - enter) / duration);
            let offset = if journey.is_cycling {
                CYCLEWAY
            } else {
                WALKWAY
            };
            let (back, ahead) = (half(before.is_some()), half(after.is_some()));
            let from = Point::new(
                here.0 - came.1 * offset - came.0 * back,
                here.1 + came.0 * offset - came.1 * back,
            );
            let to = Point::new(
                here.0 - goes.1 * offset + goes.0 * ahead,
                here.1 + goes.0 * offset + goes.1 * ahead,
            );
            let middle = if came == goes {
                Point::new((from.x + to.x) / 2.0, (from.y + to.y) / 2.0)
            } else {
                Point::new(
                    if is_horizontal { to.x } else { from.x },
                    if came.1 == 0.0 { from.y } else { to.y },
                )
            };
            let (start, end, heading, share) = if share < 0.5 {
                (from, middle, came, share * 2.0)
            } else {
                (middle, to, goes, share * 2.0 - 1.0)
            };
            let ticks_per_ten_poses = if journey.is_cycling { 7.0 } else { 9.0 };
            let pose = if is_waiting {
                0
            } else {
                ((tick - enter) * 10.0 / ticks_per_ten_poses).floor() as usize % POSES
            };
            let outfit = visual_hash(&name(journey)) as usize % OUTFITS;
            let side = side_shown(heading, self.turn);
            return Some(Traveler {
                pose: Pose {
                    at: start + (end - start) * share,
                    opacity: 1.0,
                    picture: walker(journey.is_cycling, outfit, pose, side),
                    heading,
                    is_cycling: journey.is_cycling,
                    is_moving: !is_waiting,
                },
                step,
                doing: if is_yielding {
                    Doing::WaitingForTraffic
                } else if is_waiting {
                    Doing::Waiting
                } else if control.is_some() {
                    Doing::Crossing
                } else {
                    Doing::Moving
                },
            });
        }
        None
    }
}

/// Those who go on a trip in the same way. Some can walk while others cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Party {
    pub trip: u64,
    pub is_cycling: bool,
}

impl Party {
    pub fn of(journey: &StreetJourney) -> Self {
        Self {
            trip: journey.trip,
            is_cycling: journey.is_cycling,
        }
    }
}

/// The people on journeys, who remember when they went onto a junction.
#[derive(Clone, Debug, Default)]
pub struct Walks {
    admissions: HashMap<Party, Admissions>,
}

impl Walks {
    /// Everyone who is on the map now.
    pub fn now<'a>(
        &mut self,
        city: &City,
        vehicles: impl Iterator<Item = &'a Sprite>,
        turn: usize,
    ) -> Vec<(Party, Traveler)> {
        let width = city.world.terrain().grid.width;
        let crashes = city.crash_markers();
        let crashes = crashes.iter().map(|it| it.y * width + it.x);
        let trees = city.fallen_trees().into_iter().map(|it| it.cell);
        let blocked: HashSet<_> = crashes.chain(trees).collect();
        let crossed = city.travel().crossings(city.tick).collect();
        let controls = controls(city);
        // Without junctions, nobody has to look out.
        let vehicles = vehicles.filter(|_| !controls.is_empty());
        let streets = Streets {
            width,
            is_open: &|cell| city.roads().cells()[cell].is_some() && !blocked.contains(&cell),
            controls: &controls,
            arrivals: &Arrivals::of(vehicles, width, &crossed),
            tick: city.tick,
            turn,
        };
        let mut before = std::mem::take(&mut self.admissions);
        let journeys = city.travel().journeys().iter();
        let travelers = journeys.filter_map(|journey| {
            let party = Party::of(journey);
            let mut admissions = before.remove(&party).unwrap_or_default();
            let traveler = streets.find(journey, &mut admissions);
            self.admissions.insert(party, admissions);
            Some((party, traveler?))
        });
        travelers.collect()
    }
}

fn half(is_whole: bool) -> f64 {
    if is_whole { 0.5 } else { 0.0 }
}

/// The name of the trip.
fn name(journey: &StreetJourney) -> String {
    format!("person-trip:{}", journey.trip)
}
