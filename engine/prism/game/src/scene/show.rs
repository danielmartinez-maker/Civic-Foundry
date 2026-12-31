//! The map as players see it.
//!
//! [`Show::update`] looks at the city and finds out whether there is anything new to see.
//! [`Show::frame`] then lists what to draw, from back to front.

mod lively;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use prism_city::areas::Area;
use prism_city::city::City;
use prism_city::obstructions::CrashMarker;
use prism_city::roads::RoadKind;
use prism_city::travel::StreetJourney;
use prism_city::zones::Zoning;
use prism_domain::math::hypot;

use super::art::{Catalog, Picture, SCALE, Sheet, Stage};
use super::camera::{Camera, Lay, Point, TILE_HEIGHT, TILE_WIDTH};
use super::daylight::{Daylight, Glow, Lamp, Post, hour};
use super::drawing::{Drawing, Outline, see_through, solid, stroke};
use super::garage::Garage;
use super::ground::{Ground, Tile};
use super::look::Shown;
use super::mesh::Kept;
use super::motion::{Beacon, Pace, passed};
use super::palette::Colors;
use super::rides::Ride;
use super::sprites::{Rig, Sprite, Stand, StandIn, compare, is_marker};
use super::street_life::{
    Doing, JunctionControl, Lamps, Party, Pose, Stroll, Traveler, Walks, controls, strolls,
};
use super::view::Bounds;
use super::works::{Happening, Renovation, Scenery};
use super::{charts, marks};
use crate::overlays::View;
use lively::Loose;

/// Below this zoom, small things are not drawn.
const DETAIL_ZOOM: f64 = 0.7;
/// Below this zoom, trees are not drawn.
const TREE_ZOOM: f64 = 0.65;
/// The most people that are drawn at once.
const CROWD: usize = 96;
/// How far off the screen vehicles still have their lights.
const LIGHT_REACH: f64 = 20.0;
/// How long a tick takes at normal speed.
const TICK_MS: f64 = 100.0;

/// What players do with the map, and when.
#[derive(Clone, Copy, Debug)]
pub struct Wish<'a> {
    pub overlay: Option<View>,
    pub colors: Colors,
    /// The name of the parcel to show the edge of.
    pub parcel: Option<(&'a str, charts::Fabric)>,
    pub selected: Option<(usize, usize)>,
    /// The cells that a tool goes over.
    pub path: &'a [(usize, usize)],
    /// 0 while the game is paused.
    pub speed: f64,
    /// How much of the next tick has passed.
    pub tick_share: f64,
    pub now_ms: f64,
    /// Whether the player wants less movement.
    pub is_still: bool,
    /// The size of the map on the page.
    pub screen: Point,
    /// Changes whenever the player changed the city.
    pub edits: u64,
}

/// What tests can ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub ground_rebuilds: usize,
    pub static_rebuilds: usize,
    pub zone_rebuilds: usize,
    pub object_rebuilds: usize,
    pub frames: usize,
    /// How often it was worked out how a vehicle looks.
    pub dressed_vehicles: usize,
}

/// A part of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part<'a> {
    Tiles(&'a [Tile]),
    /// A picture and how much of what is below it shows through.
    Picture(Picture, Point, f64),
    /// A picture that is dyed, cut or changed in another way.
    Shown(Shown),
    /// Moved to a point after it was scaled.
    Drawing(&'a Drawing, Point, f64),
    /// The same, but night does not make it darker.
    Bright(&'a Drawing, Point, f64),
    Glows(&'a [Glow]),
    /// What stays the same from frame to frame, so that its triangles are only made once.
    Kept(&'a Kept),
    /// Lies on the screen instead of the map.
    Fixed(&'a Drawing),
}

/// How far a sheet of pictures is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Supply {
    /// Plain shapes stand for its pictures.
    Missing,
    /// It comes when it is needed, so nothing stands for its pictures.
    Expected,
    Ready,
    /// It cannot be loaded. Plain shapes stand for its pictures too.
    Broken,
}

/// Something on the map that stays where it is.
#[derive(Clone, Debug)]
struct Placed {
    sprite: Sprite,
    /// Orders those as deep in the picture. Empty for all that is not an object.
    name: String,
    at: Point,
    bounds: Bounds,
    /// Drawn while there is no picture. Empty if nothing is.
    block: Drawing,
    /// People that are farther back than this and not farther than the last such row are
    /// drawn before it.
    row: Option<f64>,
    is_visible: bool,
}

#[derive(Clone, Debug)]
struct Car {
    sprite: Sprite,
    at: Point,
    /// Where it comes from, while it moves.
    motion: Option<(Point, Pace)>,
    /// Its way if vehicles turn smoothly.
    ride: Option<Ride>,
    /// Where the garage has it, in this game only.
    place: usize,
    /// Whether it moved in the last tick.
    is_moving: bool,
}

impl Car {
    fn at(&self, phase: f64) -> Point {
        match self.motion {
            Some((from, pace)) if phase < 1.0 => from + (self.at - from) * pace.way(phase),
            _ => self.at,
        }
    }
}

/// All of the city that decides how things that stand still look.
#[derive(Clone, Debug, PartialEq)]
struct Basis {
    elevation: Vec<f64>,
    surface_water: Vec<u8>,
    buildable: Vec<u8>,
    roads: Vec<Option<RoadKind>>,
    zones: Vec<Option<Zoning>>,
    /// The cells of each policy area.
    areas: Vec<(u32, Vec<usize>)>,
    /// With what is built there and how far it is.
    buildings: Vec<(usize, &'static str, Option<Stage>)>,
    /// The names and cells of services, utilities, depots, parks and hotels.
    facilities: Vec<(String, usize)>,
    crashes: Vec<CrashMarker>,
    controls: BTreeMap<usize, JunctionControl>,
    /// The cells of toll points.
    tolls: Vec<usize>,
    /// The cells of utilities that broke down.
    broken: Vec<usize>,
    /// The cells of streets that fallen trees, rubble or a march block.
    trees: Vec<usize>,
}

/// What of the frame changes by itself.
#[derive(Clone, Debug, Default, PartialEq)]
struct Moment {
    version: u64,
    camera: Option<Camera>,
    screen: Point,
    phase: f64,
    strolls: Option<u64>,
    cranes: Option<u32>,
    beacons: Option<Option<u32>>,
    /// Of building sites, and of buildings that change.
    works: Option<u64>,
    happenings: Option<u64>,
    /// Of the signals on the screen, in the order of the objects.
    lamps: Vec<Option<Lamps>>,
    selected: Option<(usize, usize)>,
    path: Vec<(usize, usize)>,
    /// `None` if it is always day.
    hour: Option<f64>,
}

pub struct Show {
    pub art: Rc<Catalog>,
    sheets: [Supply; Sheet::ALL.len()],
    /// The sheets with pictures that were on the map at some time.
    needs: [bool; Sheet::ALL.len()],
    /// Those that `wanted` returned.
    asked: [bool; Sheet::ALL.len()],
    /// Whether pictures of the ground arrived after it was built.
    is_ground_old: bool,
    pub camera: Camera,
    lay: Lay,
    basis: Option<Basis>,
    /// Counts all changes that need a new frame.
    version: u64,
    seen: Option<(u64, u64, usize)>,
    moment: Moment,
    ground: Ground,
    zones: Drawing,
    /// Of a flood.
    water: Drawing,
    roads: Vec<Placed>,
    plain_roads: Drawing,
    lots: Vec<Placed>,
    shadows: Vec<Placed>,
    /// For buildings without a picture of theirs.
    plain_shadows: Drawing,
    objects: Vec<Placed>,
    strolls: Vec<(Stroll, Bounds)>,
    controls: BTreeMap<usize, JunctionControl>,
    lamps: HashMap<usize, Lamps>,
    vehicles: Vec<Car>,
    vehicle_tick: u64,
    garage: Garage,
    motion_started: f64,
    motion_ms: f64,
    walks: Walks,
    travelers: Vec<(Party, Traveler)>,
    /// Cells where people cross, so that cars wait.
    crossed: HashSet<usize>,
    /// The journey that the player follows.
    tracked: Option<Party>,
    motion_time: f64,
    chart: ((Option<View>, Colors), Drawing),
    counts: Counts,
    /// What is drawn anew for each frame.
    lights: Drawing,
    dots: Drawing,
    toll_signs: Drawing,
    trouble_signs: Drawing,
    roundabouts: Drawing,
    way: Drawing,
    edge: Drawing,
    edge_source: Option<(String, charts::Fabric)>,
    selection: Drawing,
    rigs: Vec<Drawing>,
    crowd: Vec<(Pose, Point)>,
    /// All below is only for what the reference does not have.
    /// On each of the roads.
    wear: Vec<Kept>,
    /// Where people on journeys were a tick ago, by trip.
    came_from: HashMap<Party, Point>,
    renovations: HashMap<String, Renovation>,
    happenings: Vec<Happening>,
    /// How far building sites are, which goes on in ticks for who wants less movement.
    work_time: f64,
    /// What to draw in place of some objects, by their position.
    scenes: HashMap<usize, Scenery>,
    loose: Vec<Loose>,
    /// Whether days end.
    pub has_nights: bool,
    street_lamps: Vec<Post>,
    /// Light of lamps and vehicles on the ground.
    glows: Vec<Glow>,
}

impl Default for Show {
    fn default() -> Self {
        Self {
            art: Rc::default(),
            sheets: [Supply::Missing; Sheet::ALL.len()],
            needs: [false; Sheet::ALL.len()],
            asked: [false; Sheet::ALL.len()],
            is_ground_old: false,
            camera: Camera::default(),
            lay: Lay {
                width: 0,
                height: 0,
                turn: 0,
            },
            basis: None,
            version: 0,
            seen: None,
            moment: Moment::default(),
            ground: Ground::default(),
            zones: Drawing::default(),
            water: Drawing::default(),
            roads: Vec::new(),
            plain_roads: Drawing::default(),
            lots: Vec::new(),
            shadows: Vec::new(),
            plain_shadows: Drawing::default(),
            objects: Vec::new(),
            strolls: Vec::new(),
            controls: BTreeMap::new(),
            lamps: HashMap::new(),
            vehicles: Vec::new(),
            vehicle_tick: 0,
            garage: Garage::default(),
            motion_started: 0.0,
            motion_ms: TICK_MS,
            walks: Walks::default(),
            travelers: Vec::new(),
            crossed: HashSet::new(),
            tracked: None,
            motion_time: 0.0,
            chart: Default::default(),
            counts: Counts::default(),
            lights: Drawing::default(),
            dots: Drawing::default(),
            toll_signs: Drawing::default(),
            trouble_signs: Drawing::default(),
            roundabouts: Drawing::default(),
            way: Drawing::default(),
            edge: Drawing::default(),
            edge_source: None,
            selection: Drawing::default(),
            rigs: Vec::new(),
            crowd: Vec::new(),
            wear: Vec::new(),
            came_from: HashMap::new(),
            renovations: HashMap::new(),
            happenings: Vec::new(),
            work_time: 0.0,
            scenes: HashMap::new(),
            loose: Vec::new(),
            has_nights: false,
            street_lamps: Vec::new(),
            glows: Vec::new(),
        }
    }
}

impl Show {
    /// Says that the pictures of a sheet can be drawn now.
    pub fn add_sheet(&mut self, sheet: Sheet) {
        let before = std::mem::replace(&mut self.sheets[sheet as usize], Supply::Ready);
        match before {
            // Everything has its place already.
            Supply::Expected => {
                self.version += 1;
                self.is_ground_old |=
                    matches!(sheet, Sheet::Terrain | Sheet::Ground | Sheet::Nature);
            }
            _ => self.basis = None,
        }
    }

    /// Says that a sheet cannot be loaded.
    pub fn give_up(&mut self, sheet: Sheet) {
        self.sheets[sheet as usize] = Supply::Broken;
        self.basis = None;
    }

    /// Says that sheets come when they are `wanted`.
    pub fn expect_sheets(&mut self) {
        self.sheets = [Supply::Expected; Sheet::ALL.len()];
        self.basis = None;
    }

    /// The expected sheets that are needed by now, each only once.
    pub fn wanted(&mut self) -> Vec<Sheet> {
        let mut wanted = Sheet::ALL.to_vec();
        wanted.retain(|&it| {
            let at = it as usize;
            let is_new = self.needs[at] && !self.asked[at];
            is_new && self.sheets[at] == Supply::Expected
        });
        for &sheet in &wanted {
            self.asked[sheet as usize] = true;
        }
        wanted
    }

    /// Whether wanted sheets are still on their way.
    pub fn is_waiting(&self) -> bool {
        let mut sheets = self.sheets.iter().zip(&self.asked);
        sheets.any(|(&sheet, &is_asked)| is_asked && sheet == Supply::Expected)
    }

    /// Forgets the city, before another one is shown.
    pub fn close(&mut self) {
        let (art, mut camera) = (self.art.clone(), self.camera);
        let (sheets, needs, asked) = (self.sheets, self.needs, self.asked);
        camera.cancel_focus();
        let (version, counts, has_nights) = (self.version, self.counts, self.has_nights);
        *self = Self {
            art,
            sheets,
            needs,
            asked,
            camera,
            version,
            counts,
            has_nights,
            ..Self::default()
        };
    }

    /// Turns the map by a quarter around a point on the screen.
    pub fn rotate(&mut self, is_clockwise: bool, anchor: Point) {
        let lay = self.camera.lay(self.lay.width, self.lay.height);
        self.camera.rotate(is_clockwise, lay, anchor);
    }

    pub fn counts(&self) -> Counts {
        self.counts
    }

    /// Everyone who is on the map now.
    pub fn travelers(&self) -> &[(Party, Traveler)] {
        &self.travelers
    }

    /// Where people walk, on journeys and around their homes and shops, in cells.
    pub fn walkers(&self) -> impl Iterator<Item = Point> {
        let travelers = self.travelers.iter().map(|(_, it)| it.pose.at);
        travelers.chain(self.strolls.iter().map(|(it, _)| it.from))
    }

    /// Shows the way of a journey.
    pub fn track(&mut self, party: Option<Party>) {
        self.tracked = party;
        self.version += 1;
    }

    fn people_sheet(&self) -> Sheet {
        if self.art.is_rich() {
            Sheet::People
        } else {
            Sheet::Vehicles
        }
    }

    fn has(&self, sheet: Sheet) -> bool {
        self.sheets[sheet as usize] == Supply::Ready
    }

    /// Whether a sheet is there or on its way.
    fn expects(&self, sheet: Sheet) -> bool {
        matches!(
            self.sheets[sheet as usize],
            Supply::Ready | Supply::Expected
        )
    }

    fn need(&mut self, pictures: impl IntoIterator<Item = Picture>) {
        for picture in pictures {
            self.needs[picture.sheet as usize] = true;
        }
    }

    /// Builds the ground anew once its pictures are there.
    fn renew_ground(&mut self, city: &City) {
        let stand = Stand {
            city,
            art: &self.art,
            turn: self.camera.turn(),
        };
        self.counts.ground_rebuilds += 1;
        self.ground = Ground::of(stand, |it| self.has(it));
        self.is_ground_old = false;
    }

    /// The part of the map that is on the screen.
    fn view(&self, screen: Point) -> Bounds {
        Bounds {
            from: self.camera.logical_at(Point::default()),
            to: self.camera.logical_at(screen),
        }
    }

    /// Whether there is anything new to draw.
    pub fn update(&mut self, city: &City, wish: &Wish) -> bool {
        let grid = &city.world.terrain().grid;
        let (width, height) = (grid.width, grid.height);
        let is_new = self.basis.is_none() && self.seen.is_none();
        let middle = wish.screen * 0.5;
        let lay = self.camera.lay(width, height);
        self.camera
            .advance_focus(wish.now_ms, lay, middle, wish.is_still);
        self.lay = lay;
        let now = (city.tick, wish.edits, self.camera.turn());
        let is_later = self.seen != Some(now);
        if is_later || self.basis.is_none() {
            let has_new_ground = self.stand(city, wish);
            if self.art.is_rich() {
                self.follow_renovations(city);
                self.ride(city, wish);
            } else {
                self.drive(city, wish, has_new_ground);
            }
            self.signal(city);
        } else if self.is_ground_old {
            self.renew_ground(city);
        }
        if is_later {
            let water = charts::water(city, lay);
            if water != self.water {
                self.version += 1;
                self.water = water;
            }
        }
        let look = (wish.overlay, wish.colors);
        if is_later || self.chart.0 != look {
            let drawing = wish.overlay;
            let drawing = drawing.map(|view| charts::chart(city, lay, view, wish.colors));
            let chart = (look, drawing.unwrap_or_default());
            if chart != self.chart {
                self.version += 1;
                self.chart = chart;
            }
        }
        let has_moved =
            self.moment.camera != Some(self.camera) || self.moment.screen != wish.screen;
        if is_later || has_moved {
            self.walk(city);
        }
        self.seen = Some(now);
        if !wish.is_still || is_new {
            self.motion_time = (city.tick as f64 + wish.tick_share) * TICK_MS;
        }
        let source = self
            .edge_source
            .as_ref()
            .map(|(id, fabric)| (id.as_str(), *fabric));
        if is_later || has_moved || source != wish.parcel {
            let edge = self.parcel_edge(city, wish);
            if edge != self.edge {
                self.version += 1;
                self.edge = edge;
            }
            if source != wish.parcel {
                self.edge_source = wish.parcel.map(|(id, fabric)| (id.to_owned(), fabric));
            }
        }
        self.settle(wish.now_ms);
        let moment = self.moment(city, wish);
        if moment == self.moment {
            return false;
        }
        self.moment = moment;
        self.compose(city, wish);
        self.counts.frames += 1;
        true
    }

    fn parcel_edge(&self, city: &City, wish: &Wish) -> Drawing {
        let parcel = wish
            .parcel
            .and_then(|(name, fabric)| Some((city.parcels().get_parcel(name)?, fabric)));
        parcel.map_or_else(Drawing::default, |(parcel, fabric)| {
            charts::parcel(city, parcel, fabric, &self.camera, self.lay)
        })
    }

    /// Builds again what stands still, as far as it has changed. Returns whether that
    /// includes the ground, as after a turn of the map.
    fn stand(&mut self, city: &City, wish: &Wish) -> bool {
        let turn = self.camera.turn();
        let art = self.art.clone();
        let stand = Stand {
            city,
            art: &art,
            turn,
        };
        let basis = Basis::of(stand);
        let is_turned = self.seen.is_none_or(|(.., seen)| seen != turn);
        let before = self.basis.take().filter(|_| !is_turned);
        let has_same = |is_same: fn(&Basis, &Basis) -> bool| {
            before
                .as_ref()
                .is_some_and(|before| is_same(before, &basis))
        };
        let same_land = has_same(|a, b| {
            a.elevation == b.elevation
                && a.surface_water == b.surface_water
                && a.buildable == b.buildable
        });
        let same_roads = same_land && has_same(|a, b| a.roads == b.roads);
        let same_zones = same_land && has_same(|a, b| a.zones == b.zones && a.areas == b.areas);
        let same_but_crashes = same_roads
            && same_zones
            && has_same(|a, b| {
                a.buildings == b.buildings
                    && a.facilities == b.facilities
                    && a.controls == b.controls
                    && a.trees == b.trees
            });
        let mut same_objects = same_but_crashes && has_same(|a, b| a.crashes == b.crashes);
        if !same_land {
            self.counts.ground_rebuilds += 1;
            self.ground = Ground::of(stand, |it| self.has(it));
            self.is_ground_old = false;
            self.need(stand.ground().iter().map(|it| it.picture));
        }
        if !same_zones {
            self.counts.zone_rebuilds += 1;
            self.zones = self.zoned(city);
        }
        if !same_roads {
            let roads = stand.roads();
            self.plain_roads = marks::plain_roads(&roads, self.lay, |it| self.expects(it));
            self.need(roads.iter().map(|it| it.picture));
            if art.is_rich() {
                let lay = self.lay;
                let wear = roads.iter().map(|it| marks::wear(it, lay));
                self.wear = wear.map(Kept::of).collect();
                let lamps = Lamp::all(city, lay).into_iter();
                self.street_lamps = lamps.map(|it| Post::of(it, lay)).collect();
            }
            self.roads = self.place(roads);
        }
        let same_tolls = same_land && has_same(|a, b| a.tolls == b.tolls);
        if !same_tolls {
            let width = self.lay.width;
            let places = basis.tolls.iter();
            let places =
                places.map(|cell| Point::new((cell % width) as f64, (cell / width) as f64));
            self.toll_signs = marks::toll_signs(places, self.lay);
        }
        let same_trouble = same_land && has_same(|a, b| a.broken == b.broken && a.trees == b.trees);
        if !same_trouble {
            let width = self.lay.width;
            let places = basis.broken.iter().chain(&basis.trees);
            let places =
                places.map(|cell| Point::new((cell % width) as f64, (cell / width) as f64));
            self.trouble_signs = marks::trouble_signs(places, self.lay);
        }
        let mut has_changed = !same_roads || !same_zones || !same_tolls || !same_trouble;
        // Crashes come and go all the time in a large city, and all else takes long.
        if same_but_crashes
            && !same_objects
            && let Some(is_new) = self.change_markers(stand, wish)
        {
            same_objects = true;
            has_changed |= is_new;
        }
        if !same_objects {
            self.controls = basis.controls.clone();
            let places = self.controls.iter();
            let places = places.filter(|(_, it)| **it == JunctionControl::Roundabout);
            let width = self.lay.width;
            let places =
                places.map(|(cell, _)| Point::new((cell % width) as f64, (cell / width) as f64));
            self.roundabouts = marks::roundabouts(places, self.lay);
            self.find_strolls(city);
            let lay = self.lay;
            let named = stand.named_objects().into_iter();
            let (names, objects): (Vec<_>, Vec<_>) = named.map(|it| (it.1, it.2)).unzip();
            let is_same =
                same_roads && (self.objects.iter().map(|it| &it.sprite)).eq(objects.iter());
            if !is_same {
                has_changed = true;
                self.counts.object_rebuilds += 1;
                if art.is_rich() && before.is_some() && !wish.is_still {
                    self.notice(&objects, wish);
                } else {
                    self.happenings.clear();
                }
                let below = |what: fn(Picture) -> Option<Picture>| {
                    let mut sprites = Vec::new();
                    for it in &objects {
                        match &it.work {
                            Some(work) => sprites.extend(work.below(what).map(|at| it.with(at))),
                            None => sprites.extend(what(it.picture).map(|at| it.with(at))),
                        }
                    }
                    self.place(sprites)
                };
                let (lots, shadows) = (below(Picture::lot), below(Picture::shadow));
                (self.lots, self.shadows) = (lots, shadows);
                self.plain_shadows = marks::shadows(&objects, lay, |it| self.expects(it));
                // Buildings must not be gone for a moment when they are finished.
                let shown = objects.iter().map(|it| it.picture).chain(stand.coming());
                let with_ground = |it: Picture| [Some(it), it.lot(), it.shadow()];
                self.need(shown.flat_map(with_ground).flatten());
                let has_works = objects.iter().any(|it| it.work.is_some());
                if !self.strolls.is_empty() || has_works {
                    self.needs[self.people_sheet() as usize] = true;
                }
                self.objects = self.place(objects);
                for (placed, name) in self.objects.iter_mut().zip(names) {
                    placed.name = name;
                }
                self.mark_rows();
            }
        }
        if has_changed {
            self.counts.static_rebuilds += 1;
            self.version += 1;
        }
        self.basis = Some(basis);
        !same_land
    }

    /// Puts other signs where a crash came or went. Returns whether there are any, or `None` if
    /// everything has to be built again.
    fn change_markers(&mut self, stand: Stand, wish: &Wish) -> Option<bool> {
        // Only there, all that is being built is in one order with the rest.
        if !self.art.is_rich() {
            return None;
        }
        let lay = self.lay;
        let markers = stand.markers().into_iter();
        let mut new: HashMap<_, _> = markers.map(|it| (it.2.key.clone(), it)).collect();
        let mut gone = HashSet::new();
        for (position, placed) in self.objects.iter().enumerate() {
            let sprite = &placed.sprite;
            if !is_marker(&sprite.key) {
                continue;
            }
            if new.get(&sprite.key).is_some_and(|it| it.2 == *sprite) {
                new.remove(&sprite.key);
            } else {
                gone.insert(position);
            }
        }
        // Trees on roundabouts have shadows, which are not among the objects.
        let has_more = |it: &Sprite| it.picture.lot().or(it.picture.shadow()).is_some();
        let mut changed = gone.iter().map(|&it| &self.objects[it].sprite);
        if changed.any(has_more) || new.values().any(|it| has_more(&it.2)) {
            return None;
        }
        let new = new.into_values().map(|(_, name, sprite)| {
            let placed = self.place(vec![sprite]).pop()?;
            Some(Placed { name, ..placed })
        });
        let mut new: Vec<_> = new.collect::<Option<_>>()?;
        let order =
            |a: &Placed, b: &Placed| compare((&a.sprite, &a.name), (&b.sprite, &b.name), lay);
        new.sort_by(order);
        let place = |it: &Placed| {
            let place = self
                .objects
                .partition_point(|other| order(other, it).is_lt());
            // Names that say the same are in the order in which they were found.
            let next = self.objects.get(place);
            next.is_none_or(|next| order(next, it).is_ne())
                .then_some(place)
        };
        let places: Vec<_> = new.iter().map(place).collect::<Option<_>>()?;
        self.find_strolls(stand.city);
        if !self.strolls.is_empty() {
            self.needs[self.people_sheet() as usize] = true;
        }
        if gone.is_empty() && new.is_empty() {
            return Some(false);
        }
        if wish.is_still {
            self.happenings.clear();
        }
        self.need(new.iter().map(|it| it.sprite.picture));
        let old = std::mem::take(&mut self.objects).into_iter().map(Some);
        let mut new = places.into_iter().zip(new).peekable();
        for (position, old) in old.chain([None]).enumerate() {
            while let Some((_, it)) = new.next_if(|it| it.0 == position) {
                self.objects.push(it);
            }
            self.objects
                .extend(old.filter(|_| !gone.contains(&position)));
        }
        self.mark_rows();
        Some(true)
    }

    fn find_strolls(&mut self, city: &City) {
        let lay = self.lay;
        let strolls = strolls(city).into_iter();
        let strolls = strolls.map(|stroll| (stroll, stroll_bounds(&stroll, lay)));
        self.strolls = strolls.collect();
    }

    /// Finds the objects behind which people are drawn.
    fn mark_rows(&mut self) {
        let has_people = !self.strolls.is_empty();
        let mut last = f64::NEG_INFINITY;
        for placed in &mut self.objects {
            placed.row = (has_people && placed.at.y > last).then_some(placed.at.y);
            last = placed.row.unwrap_or(last);
        }
    }

    fn zoned(&self, city: &City) -> Drawing {
        let mut drawing = Drawing::default();
        for (cell, zone) in city.zones().cells().iter().enumerate() {
            if let Some(zone) = *zone {
                let (x, y) = (cell % self.lay.width, cell / self.lay.width);
                let at = Point::new(x as f64, y as f64);
                drawing.polygon(&self.lay.diamond(at), marks::zone_paint(zone));
            }
        }
        for (number, area) in city.areas().list() {
            for cell in &area.cells {
                let (x, y) = (cell % self.lay.width, cell / self.lay.width);
                let at = Point::new(x as f64, y as f64);
                drawing.polygon(&self.lay.diamond(at), marks::area_paint(*number));
            }
        }
        drawing
    }

    fn place(&self, sprites: Vec<Sprite>) -> Vec<Placed> {
        let place = |sprite: Sprite| {
            let at = self.lay.logical(sprite.at);
            let (bounds, block) = match sprite.stand_in {
                _ if self.expects(sprite.picture.sheet) => {
                    let mut bounds = Bounds::of_picture(sprite.picture, at);
                    if sprite.work.is_some() {
                        bounds.include(Bounds::of_picture(sprite.finished(), at));
                    }
                    (bounds, Drawing::default())
                }
                StandIn::Block(block, height) => {
                    let base = self.lay.diamond(sprite.at).map(|it| it - at);
                    let reach = Point::new(TILE_WIDTH / 2.0 + 1.0, TILE_HEIGHT / 2.0 + 1.0);
                    let up = Point::new(0.0, height);
                    let bounds = Bounds {
                        from: at - reach - up,
                        to: at + reach,
                    };
                    (bounds, marks::block(block, height, base))
                }
                _ => (Bounds::NONE, Drawing::default()),
            };
            Placed {
                sprite,
                name: String::new(),
                at,
                bounds,
                block,
                row: None,
                is_visible: false,
            }
        };
        sprites.into_iter().map(place).collect()
    }

    /// Lets vehicles go on from where they are drawn now, unless the ground is new.
    fn drive(&mut self, city: &City, wish: &Wish, has_new_ground: bool) {
        let stand = Stand {
            city,
            art: &self.art,
            turn: self.camera.turn(),
        };
        let sprites = stand.vehicles();
        let is_next = !has_new_ground && city.tick == self.vehicle_tick + 1;
        let is_smooth = is_next && wish.speed > 0.0 && !wish.is_still;
        // As they were last drawn.
        let phase = self.moment.phase;
        let before: HashMap<_, _> = self
            .vehicles
            .iter()
            .map(|it| (&it.sprite.key, it))
            .collect();
        let shown: Vec<_> = sprites.iter().map(|it| it.picture).collect();
        let drive = |sprite: Sprite| {
            let at = self.lay.logical(sprite.at);
            let from = before.get(&sprite.key);
            let from = from.filter(|_| is_smooth && self.has(sprite.picture.sheet));
            let from = from.map(|car| car.at(phase)).filter(|&from| {
                let way = at - from;
                let distance = hypot(way.x, way.y);
                distance > 0.01 && distance <= TILE_WIDTH * 1.5
            });
            let was_moving = before.get(&sprite.key).is_some_and(|it| it.is_moving);
            let mut is_moving = false;
            let motion = from.map(|from| {
                let has_to_wait = |cell| self.crossed.contains(&cell);
                let is_stopping =
                    sprite.is_queued || sprite.ahead.is_some_and(|it| has_to_wait(it.cell));
                let pace = if is_stopping {
                    Pace::Braking
                } else if was_moving {
                    Pace::Steady
                } else {
                    Pace::PullingAway
                };
                is_moving = !is_stopping;
                (from, pace)
            });
            Car {
                sprite,
                at,
                motion,
                ride: None,
                place: 0,
                is_moving,
            }
        };
        let vehicles: Vec<_> = sprites.into_iter().map(drive).collect();
        self.need(shown);
        if !vehicles.is_empty() || !self.vehicles.is_empty() {
            self.version += 1;
        }
        self.vehicles = vehicles;
        self.start_tick(city, wish);
    }

    fn start_tick(&mut self, city: &City, wish: &Wish) {
        self.vehicle_tick = city.tick;
        self.motion_started = wish.now_ms;
        self.motion_ms = TICK_MS / f64::max(1.0, wish.speed);
    }

    /// How far vehicles are on their way, from 0 to 1.
    fn phase(&self, wish: &Wish) -> f64 {
        let is_still = wish.speed == 0.0 || wish.is_still;
        passed(wish.now_ms - self.motion_started, self.motion_ms, is_still)
    }

    fn signal(&mut self, city: &City) {
        let turn = self.camera.turn();
        let signals = self.controls.iter().filter_map(|(&cell, control)| {
            let JunctionControl::Signal(timing) = *control else {
                return None;
            };
            Some((cell, Lamps::at(timing, city.tick, turn)))
        });
        self.lamps = signals.collect();
    }

    fn walk(&mut self, city: &City) {
        let vehicles = self.vehicles.iter().map(|it| &it.sprite);
        let travelers = self.walks.now(city, vehicles, self.camera.turn());
        let crossings = city.travel().crossings(city.tick);
        let journeys = city.travel().journeys();
        let crossing = travelers.iter().filter_map(|&(party, traveler)| {
            let is_crossing = traveler.doing == Doing::Crossing;
            let journey = journeys.iter().find(|it| Party::of(it) == party);
            Some(journey.filter(|_| is_crossing)?.cells[traveler.step])
        });
        let crossed = crossings.chain(crossing).collect();
        if travelers != self.travelers || crossed != self.crossed {
            self.version += 1;
        }
        if !travelers.is_empty() {
            self.needs[self.people_sheet() as usize] = true;
        }
        self.travelers = travelers;
        self.crossed = crossed;
    }

    /// Everyone that is on the screen: first those on journeys, and then the others.
    fn people(&self, wish: &Wish, frame: u64) -> Vec<(Pose, Point)> {
        if self.camera.zoom() < DETAIL_ZOOM {
            return Vec::new();
        }
        let view = self.view(wish.screen);
        // People stand on their point, so they are seen from farther below.
        let near = Bounds {
            from: view.from - Point::new(6.0, 5.0),
            to: view.to + Point::new(6.0, 12.0),
        };
        let place = |pose: Pose| (pose, self.lay.logical(pose.at));
        let travelers = self.travelers.iter().filter(|_| !wish.is_still);
        let travelers = travelers.map(|&(_, traveler)| place(traveler.pose));
        let travelers = travelers.filter(|&(_, at)| near.contains(at));
        let ms = frame as f64 * 1000.0 / 30.0;
        let strolls = self.strolls.iter().filter(|(_, it)| it.touches(view));
        let strolls = strolls.map(|(stroll, _)| place(stroll.pose(ms, self.camera.turn())));
        travelers.chain(strolls).take(CROWD).collect()
    }

    fn moment(&self, city: &City, wish: &Wish) -> Moment {
        let view = self.view(wish.screen);
        let has_details = self.camera.zoom() >= DETAIL_ZOOM;
        let is_seen = |(_, bounds): &(Stroll, Bounds)| bounds.touches(view);
        let has_strolls =
            has_details && self.has(self.people_sheet()) && self.strolls.iter().any(is_seen);
        let has_motion = self.vehicles.iter().any(|it| it.motion.is_some());
        let phase = if has_motion || self.has_motion() {
            self.phase(wish)
        } else {
            1.0
        };
        let near = view.grown(LIGHT_REACH);
        let is_lit = |car: &Car| {
            if car.ride.is_some() {
                return self.is_lit(car, wish, phase);
            }
            matches!(car.sprite.rig, Rig::Beacon(_)) && near.contains(car.at(phase))
        };
        let has_beacons = has_details && self.vehicles.iter().any(is_lit);
        let is_crane = |it: &Placed| {
            matches!(it.sprite.rig, Rig::Crane(_))
                && self.has(it.sprite.picture.sheet)
                && it.bounds.touches(view)
        };
        let signals = self.objects.iter().filter(|it| {
            matches!(it.sprite.rig, Rig::Lamps)
                && self.has(it.sprite.picture.sheet)
                && it.bounds.touches(view)
        });
        let lamps = signals.map(|it| self.lamps_at(it.sprite.at)).collect();
        let is_running = wish.speed > 0.0 && !wish.is_still;
        Moment {
            version: self.version,
            camera: Some(self.camera),
            screen: wish.screen,
            phase,
            strolls: has_strolls.then(|| self.street_frame()),
            cranes: (self.objects.iter().any(is_crane)).then(|| self.crane_frame()),
            lamps,
            works: self.has_works(wish).then(|| {
                if wish.is_still {
                    city.tick
                } else {
                    self.street_frame()
                }
            }),
            happenings: (!self.happenings.is_empty()).then_some((wish.now_ms * 0.06) as u64),
            beacons: has_beacons.then(|| is_running.then(|| Beacon::frame(wish.now_ms))),
            selected: wish.selected,
            path: wish.path.to_vec(),
            hour: self.has_nights.then(|| hour(city.tick)),
        }
    }

    fn lamps_at(&self, Point { x, y }: Point) -> Option<Lamps> {
        let cell = y as usize * self.lay.width + x as usize;
        self.lamps.get(&cell).copied()
    }

    fn street_frame(&self) -> u64 {
        (self.motion_time * 0.03).floor() as u64
    }

    fn crane_frame(&self) -> u32 {
        ((self.motion_time % 10_000.0) * 0.024).floor() as u32
    }

    /// Draws what differs from frame to frame.
    fn compose(&mut self, city: &City, wish: &Wish) {
        let (view, zoom, lay) = (self.view(wish.screen), self.camera.zoom(), self.lay);
        let below = self.roads.iter_mut().chain(&mut self.lots);
        let below = below.chain(&mut self.shadows);
        for placed in below.chain(&mut self.objects) {
            let is_near = zoom >= TREE_ZOOM || !placed.sprite.key.starts_with("tree:");
            placed.is_visible = is_near && placed.bounds.touches(view);
        }
        let phase = self.moment.phase;
        let mut lights = Drawing::default();
        let is_rich = self.art.is_rich();
        if zoom >= DETAIL_ZOOM && !is_rich {
            for car in &self.vehicles {
                let ahead = car.sprite.ahead;
                let ahead = ahead.filter(|_| self.has(car.sprite.picture.sheet));
                if ahead.is_some_and(|it| self.crossed.contains(&it.cell)) {
                    marks::brake_lights(
                        car.sprite.picture.sheet,
                        car.sprite.side,
                        car.at(phase),
                        &mut lights,
                    );
                }
            }
            let near = view.grown(LIGHT_REACH);
            for car in &self.vehicles {
                let at = car.at(phase);
                if let (Rig::Beacon(beacon), true) = (car.sprite.rig, near.contains(at)) {
                    marks::beacon(beacon, self.moment.beacons.flatten(), at, &mut lights);
                }
            }
        }
        self.lights = lights;
        let sprites = self.vehicles.iter().map(|it| &it.sprite);
        // Brake lights say who waits, so only those without pictures need more.
        let sprites = sprites.filter(|it| !is_rich || !self.expects(it.picture.sheet));
        let sprites: Vec<_> = sprites.cloned().collect();
        if is_rich {
            self.enliven(city, wish);
        }
        self.dots = marks::vehicle_dots(&sprites, lay, zoom, |it| self.expects(it));
        self.crowd = if !is_rich && self.has(Sheet::Vehicles) {
            self.people(wish, self.moment.strolls.unwrap_or(0))
        } else {
            Vec::new()
        };
        self.way = self.tracked_way(city);
        self.selection = charts::selection(wish.path, wish.selected, &self.camera, lay);
        let frame = self.moment.cranes.unwrap_or(0);
        let rig = |placed: &Placed| {
            if !placed.is_visible || !self.has(placed.sprite.picture.sheet) {
                return Drawing::default();
            }
            match placed.sprite.rig {
                Rig::Crane(height) => marks::crane(&placed.sprite.key, height, frame),
                Rig::Lamps => {
                    let style = self.art.style(placed.sprite.picture);
                    let lamps = self.lamps_at(placed.sprite.at);
                    lamps.map_or_else(Drawing::default, |it| marks::lamps(it, style))
                }
                _ => Drawing::default(),
            }
        };
        self.rigs = self.objects.iter().map(rig).collect();
    }

    fn tracked_journey<'a>(&self, city: &'a City) -> Option<&'a StreetJourney> {
        let party = self.tracked?;
        let journeys = city.travel().journeys().iter();
        journeys.rev().find(|it| Party::of(it) == party)
    }

    /// The columns and rows that a tracked journey goes over.
    pub fn tracked_cells(&self, city: &City) -> Vec<(usize, usize)> {
        let width = city.world.terrain().grid.width;
        let journey = self.tracked_journey(city);
        let cells = journey.into_iter().flat_map(|it| it.cells.iter());
        cells.map(|&cell| (cell % width, cell / width)).collect()
    }

    /// The way of the journey that the player follows, and who is on it.
    fn tracked_way(&self, city: &City) -> Drawing {
        let mut drawing = Drawing::default();
        let journey = self.tracked_journey(city);
        let traveler = self
            .travelers
            .iter()
            .find(|(party, _)| Some(*party) == self.tracked);
        let (Some(journey), Some(&(party, traveler))) = (journey, traveler) else {
            return drawing;
        };
        let points = journey.cells.iter().map(|&cell| {
            let (x, y) = (cell % self.lay.width, cell / self.lay.width);
            self.lay.logical(Point::new(x as f64, y as f64))
        });
        let way = Outline::Lines(vec![points.collect()]);
        drawing.trace(way, stroke(see_through(0x23_e5ef, 0.85), 2.0));
        let at = self.on_the_way(party, traveler.pose);
        let at = self.lay.logical(at) - Point::new(0.0, 4.0);
        drawing.trace(Outline::circle(at, 8.0), stroke(solid(0xff_e16c), 1.6));
        drawing
    }

    /// How everything is lit.
    pub fn daylight(&self) -> Daylight {
        self.moment.hour.map_or(Daylight::NOON, Daylight::at_hour)
    }

    /// Everything to draw, from back to front.
    pub fn frame(&self) -> Vec<Part<'_>> {
        let view = self.view(self.moment.screen);
        let has_waves = self.camera.zoom() >= DETAIL_ZOOM;
        fn whole(drawing: &Drawing) -> Part<'_> {
            Part::Drawing(drawing, Point::new(0.0, 0.0), 1.0)
        }
        let mut parts = vec![Part::Kept(&self.ground.base)];
        let chunks = self.ground.chunks.iter();
        let chunks: Vec<_> = chunks.filter(|it| it.bounds.touches(view)).collect();
        if self.art.is_rich() {
            parts.extend(chunks.iter().map(|it| Part::Tiles(&it.tiles)));
            for chunk in &chunks {
                parts.push(Part::Tiles(&chunk.patches));
                parts.push(Part::Kept(&chunk.surface));
                if has_waves {
                    parts.push(Part::Kept(&chunk.waves));
                }
            }
        } else {
            for chunk in chunks {
                parts.push(Part::Tiles(&chunk.tiles));
                parts.push(Part::Kept(&chunk.surface));
                if has_waves {
                    parts.push(Part::Kept(&chunk.waves));
                }
            }
        }
        parts.push(whole(&self.zones));
        let is_visible =
            |placed: &&Placed| placed.is_visible && self.has(placed.sprite.picture.sheet);
        let is_rich = self.art.is_rich();
        let roads = self.roads.iter().filter(is_visible);
        parts.extend(roads.map(|it| self.lay_out(it, false)));
        parts.push(whole(&self.plain_roads));
        if has_waves {
            let worn = self.roads.iter().zip(&self.wear);
            let worn = worn.filter(|(road, _)| road.is_visible);
            parts.extend(worn.map(|(_, wear)| Part::Kept(wear)));
        }
        parts.push(whole(&self.roundabouts));
        let lots = self.lots.iter().filter(is_visible);
        parts.extend(lots.map(|it| self.lay_out(it, false)));
        let shadows = self.shadows.iter().filter(is_visible);
        parts.extend(shadows.map(|it| self.lay_out(it, true)));
        parts.push(whole(&self.plain_shadows));
        // Buildings and trees stand in it.
        parts.push(whole(&self.water));
        parts.push(Part::Glows(&self.glows));
        if is_rich {
            parts.extend(self.stand_out());
        } else {
            parts.extend(self.plain_objects());
        }
        parts.push(whole(&self.toll_signs));
        parts.push(whole(&self.trouble_signs));
        for drawing in [&self.dots, &self.lights, &self.way, &self.chart.1] {
            parts.push(Part::Bright(drawing, Point::new(0.0, 0.0), 1.0));
        }
        parts.push(Part::Fixed(&self.edge));
        parts.push(Part::Fixed(&self.selection));
        parts.retain(|part| match part {
            Part::Tiles(tiles) => !tiles.is_empty(),
            Part::Drawing(drawing, ..) | Part::Bright(drawing, ..) | Part::Fixed(drawing) => {
                !drawing.0.is_empty()
            }
            Part::Glows(glows) => !glows.is_empty(),
            Part::Kept(kept) => !kept.drawing.0.is_empty(),
            Part::Shown(shown) => shown.opacity > 0.0,
            Part::Picture(..) => true,
        });
        parts
    }

    /// Objects with the people between them, and then vehicles, like the reference.
    fn plain_objects(&self) -> Vec<Part<'_>> {
        let mut parts = Vec::new();
        let mut people = self.people_by_row();
        for (position, placed) in self.objects.iter().enumerate() {
            parts.extend(people.remove(&Some(position)).unwrap_or_default());
            if !placed.is_visible {
                continue;
            }
            if self.has(placed.sprite.picture.sheet) {
                parts.push(Part::Picture(placed.sprite.picture, placed.at, 1.0));
                parts.push(Part::Drawing(&self.rigs[position], placed.at, SCALE));
            } else {
                // Empty while the picture is loading.
                parts.push(Part::Drawing(&placed.block, placed.at, 1.0));
            }
        }
        parts.extend(people.remove(&None).unwrap_or_default());
        for car in &self.vehicles {
            if self.has(car.sprite.picture.sheet) {
                let at = car.at(self.moment.phase);
                parts.push(Part::Picture(car.sprite.picture, at, 1.0));
            }
        }
        parts
    }

    /// People by the position of the object that they are right behind, or `None` for those
    /// in front of all.
    fn people_by_row(&self) -> HashMap<Option<usize>, Vec<Part<'_>>> {
        let rows = self.objects.iter().enumerate();
        let rows: Vec<_> = rows.filter_map(|(at, it)| Some((it.row?, at))).collect();
        let mut people: HashMap<_, Vec<_>> = HashMap::new();
        for &(pose, at) in &self.crowd {
            let row = rows.partition_point(|&(row, _)| row <= at.y);
            let object = rows.get(row).map(|&(_, object)| object);
            let part = Part::Picture(pose.picture, at, pose.opacity);
            people.entry(object).or_default().push(part);
        }
        people
    }
}

fn stroll_bounds(stroll: &Stroll, lay: Lay) -> Bounds {
    let (dx, dy) = stroll.step;
    let to = stroll.from + Point::new(dx, dy) * stroll.length;
    let mut bounds = Bounds::NONE;
    for at in [stroll.from, to] {
        let at = lay.logical(at);
        bounds.include(Bounds {
            from: at - Point::new(6.0, 12.0),
            to: at + Point::new(6.0, 5.0),
        });
    }
    bounds
}

impl Basis {
    fn of(stand: Stand) -> Self {
        let city = stand.city;
        let terrain = city.world.terrain();
        let buildings = city.buildings().on_lots().iter();
        let buildings = buildings.map(|(&cell, it)| (cell, it.definition.id, stand.stage(cell)));
        let services = city
            .services()
            .list()
            .iter()
            .map(|it| (it.id.clone(), it.cell));
        let utilities = city
            .utilities()
            .list()
            .iter()
            .map(|it| (format!("{}{:?}", it.id, it.source), it.cell));
        let depots = city.transit().fleet().depots().iter();
        let depots = depots.map(|(number, it)| (number.to_string(), it.cell));
        let parks = city.parks().list();
        let parks = parks.map(|(cell, kind)| (format!("{kind:?}"), cell));
        let hotels = city.hotels().list();
        let hotels = hotels.map(|(cell, it)| (format!("{:?}", it.kind), cell));
        let stadium = city.stadium().map(|it| ("stadium".to_owned(), it.cell()));
        let college = city.training().college();
        let college = college.map(|it| ("college".to_owned(), it.cell));
        let libraries = city.libraries().list();
        let libraries = libraries.map(|(cell, _)| ("library".to_owned(), cell));
        let shelters = city.shelters().list();
        let shelters = shelters.map(|(cell, _)| ("shelter".to_owned(), cell));
        let childcare = city.childcare().list();
        let childcare = childcare.map(|(cell, _)| ("childcare".to_owned(), cell));
        let funerals = city.funerals().list();
        let funerals = funerals.map(|(cell, it)| (format!("{:?}", it.kind), cell));
        let heating = city.heating().plants();
        let heating = heating.map(|cell| ("heating".to_owned(), cell));
        Self {
            elevation: terrain.elevation.clone(),
            surface_water: terrain.surface_water.clone(),
            buildable: terrain.buildable.clone(),
            roads: city.roads().cells().to_vec(),
            zones: city.zones().cells().to_vec(),
            areas: {
                let areas = city.areas().list().iter();
                let cells = |it: &Area| it.cells.iter().copied().collect();
                areas.map(|(number, it)| (*number, cells(it))).collect()
            },
            buildings: buildings.collect(),
            facilities: services
                .chain(utilities)
                .chain(depots)
                .chain(parks)
                .chain(hotels)
                .chain(stadium)
                .chain(college)
                .chain(libraries)
                .chain(shelters)
                .chain(childcare)
                .chain(funerals)
                .chain(heating)
                .collect(),
            crashes: city.crash_markers(),
            controls: controls(city),
            tolls: city.tolls().points().collect(),
            broken: {
                let all = city.utilities().list().iter();
                let broken = all.filter(|it| it.health.is_broken());
                broken.map(|it| it.cell).collect()
            },
            trees: {
                let trees = city.fallen_trees().into_iter().map(|it| it.cell);
                let march = city.march_street().map(|it| it[0].max(it[1]));
                trees.chain(city.rubble()).chain(march).collect()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use prism_city::parks::ParkKind;

    use super::*;

    fn wish(now_ms: f64) -> Wish<'static> {
        Wish {
            overlay: None,
            colors: Colors::Usual,
            parcel: None,
            selected: None,
            path: &[],
            speed: 0.0,
            tick_share: 0.0,
            now_ms,
            is_still: false,
            screen: Point::new(4000.0, 3000.0),
            edits: 0,
        }
    }

    fn pictures(show: &Show) -> usize {
        let is_picture = |part: &&Part| matches!(part, Part::Picture(..) | Part::Shown(_));
        show.frame().iter().filter(is_picture).count()
    }

    #[test]
    fn sheets_are_wanted_once_and_only_if_the_map_needs_them() {
        let city = City::living().ok().expect("a city");
        let mut show = Show::default();
        show.expect_sheets();
        assert!(!show.is_waiting());
        show.camera.zoom_by(0.5, Point::default());
        show.update(&city, &wish(0.0));
        let wanted = show.wanted();
        for sheet in [Sheet::Ground, Sheet::Streets, Sheet::Public, Sheet::Yards] {
            assert!(wanted.contains(&sheet), "{}", sheet.name());
        }
        // Nothing is being built, and nothing crashed.
        assert!(!wanted.contains(&Sheet::Sites));
        assert!(!wanted.contains(&Sheet::Towers));
        assert_eq!(show.wanted(), []);
        assert!(show.is_waiting());

        // Nothing stands for what is on its way.
        assert_eq!(pictures(&show), 0);
        assert!(show.objects.iter().all(|it| it.block.0.is_empty()));
        let counts = show.counts();
        for &sheet in &wanted {
            show.add_sheet(sheet);
        }
        assert!(!show.is_waiting());
        assert!(show.update(&city, &wish(1.0)));
        assert!(pictures(&show) > 100);
        assert!(!show.ground.chunks[0].tiles.is_empty());
        let after = show.counts();
        assert_eq!(after.object_rebuilds, counts.object_rebuilds);
        assert_eq!(after.ground_rebuilds, counts.ground_rebuilds + 1);
        assert!(!show.update(&city, &wish(2.0)));
    }

    #[test]
    fn a_park_shows_as_soon_as_it_is_built_and_until_it_is_cleared() {
        let mut city = City::living().ok().expect("a city");
        let mut show = Show::rich();
        show.update(&city, &wish(0.0));
        let edited = |edits| Wish {
            edits,
            ..wish(edits as f64)
        };
        let count = |show: &Show| {
            let keys = show.objects.iter().map(|it| &it.sprite.key);
            keys.filter(|it| it.starts_with("park:")).count()
        };
        assert_eq!(count(&show), 0);
        let grid = city.world.terrain().grid;
        let cell = (0..grid.len()).find(|&cell| {
            let (x, y) = ((cell % grid.width) as f64, (cell / grid.width) as f64);
            city.place_park(ParkKind::Playground, x, y).is_ok()
        });
        show.update(&city, &edited(1));
        assert_eq!(count(&show), 1);
        city.tear_down(cell.expect("room for a park"))
            .expect("a park");
        show.update(&city, &edited(2));
        assert_eq!(count(&show), 0);
    }

    #[test]
    fn blocks_stand_for_a_sheet_that_cannot_be_loaded() {
        let city = City::living().ok().expect("a city");
        let mut show = Show::default();
        show.expect_sheets();
        show.update(&city, &wish(0.0));
        for sheet in show.wanted() {
            show.give_up(sheet);
        }
        assert!(show.update(&city, &wish(1.0)));
        assert!(!show.is_waiting());
        assert!(show.objects.iter().any(|it| !it.block.0.is_empty()));
    }

    #[test]
    fn a_new_roundabout_shows_at_once_and_has_no_sign() {
        let mut city = City::living().ok().unwrap();
        let cell = (0..).find(|&it| city.junction(it).is_some()).unwrap();
        let width = city.world.terrain().grid.width;
        let place = format!("{},{}", cell % width, cell / width);
        for mut show in [Show::default(), Show::rich()] {
            show.update(&city, &wish(0.0));
            let has = |show: &Show, name: &str| {
                let key = format!("{name}:{place}");
                show.objects.iter().any(|it| *it.sprite.key == *key)
            };
            assert!(has(&show, "junction") && show.roundabouts.0.is_empty());
            assert_eq!(city.toggle_roundabout(cell), Ok(true));
            let after_edit = Wish {
                edits: 1,
                ..wish(1.0)
            };
            show.update(&city, &after_edit);
            assert!(!has(&show, "junction") && has(&show, "tree:roundabout"));
            assert!(!show.roundabouts.0.is_empty());
            assert_eq!(city.toggle_roundabout(cell), Ok(false));
        }
    }
}
