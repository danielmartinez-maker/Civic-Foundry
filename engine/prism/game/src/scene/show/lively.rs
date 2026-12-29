//! What brings the map to life: vehicles and people that move without steps, and buildings
//! that grow, vanish and change.

use std::collections::{HashMap, HashSet};

use prism_city::city::City;
use prism_domain::math::hypot;

use super::super::art::{Picture, Sheet};
use super::super::camera::{Point, TILE_WIDTH};
use super::super::daylight::{Glow, Post};
use super::super::drawing::Drawing;
use super::super::extras::{PERSON, VEHICLE, passerby};
use super::super::look::Shown;
use super::super::rides::{self, Ride, Spot};
use super::super::sprites::{Rig, Sprite, Stand};
use super::super::street_life::{JunctionControl, Party, Pose};
use super::super::view::Bounds;
use super::super::works::{Change, Clock, Happening, Scenery};
use super::{Car, DETAIL_ZOOM, LIGHT_REACH, Pace, Part, Placed, Show, TICK_MS, Wish};

/// The most people that are drawn at once.
const CROWD: usize = 160;
/// When more buildings change at once, as after a jump in time, nobody could follow.
const MOST_CHANGES: usize = 40;
/// How far off the screen something can still be seen, for all that moves.
const REACH: f64 = 40.0;
/// How far from its place in the middle of the street a vehicle can be drawn, in cells: it is on
/// its way from up to 1.5 cells away, on a curve, in a lane or around an island.
const ASTRAY: f64 = 3.0;

/// Something between the objects, by how far in front it is.
#[derive(Clone, Debug)]
pub(super) struct Loose {
    y: f64,
    thing: Thing,
}

#[derive(Clone, Debug)]
enum Thing {
    /// With the place where its drawings start.
    Scenery(Scenery, Point),
    /// A vehicle and its lights, or someone who walks.
    Moving(Shown, Drawing),
    /// A street lamp, by its position.
    Post(usize),
}

impl Loose {
    fn moving(shown: Shown, lights: Drawing) -> Self {
        Self {
            y: shown.at.y,
            thing: Thing::Moving(shown, lights),
        }
    }

    fn draw<'a>(&'a self, show: &'a Show, all: &mut Vec<Part<'a>>) {
        match &self.thing {
            Thing::Scenery(scenery, at) => all.extend(parts(scenery, *at, show)),
            Thing::Moving(shown, lights) => {
                if show.has(shown.picture.sheet) && shown.opacity > 0.0 {
                    all.push(Part::Shown(*shown));
                }
                all.push(Part::Bright(lights, Point::default(), 1.0));
            }
            Thing::Post(position) => {
                let post = &show.street_lamps[*position];
                all.push(Part::Kept(&post.post));
                if show.are_lamps_on() {
                    all.extend([Part::Kept(&post.shine), Part::Glows(&post.halo)]);
                }
            }
        }
    }
}

fn parts<'a>(scenery: &'a Scenery, at: Point, show: &'a Show) -> impl Iterator<Item = Part<'a>> {
    let has = |shown: &&Shown| show.has(shown.picture.sheet) && shown.opacity > 0.0;
    let drawing = move |drawing: &'a Drawing| Part::Drawing(drawing, at, 1.0);
    let shown = scenery.shown.iter().filter(has);
    let people = scenery.people.iter().filter(has);
    let shine = [
        Part::Bright(&scenery.lamps, at, 1.0),
        Part::Glows(&scenery.glows),
    ];
    std::iter::once(drawing(&scenery.back))
        .chain(shown.map(|it| Part::Shown(*it)))
        .chain([drawing(&scenery.front)])
        .chain(shine)
        .chain(people.map(|it| Part::Shown(*it)))
        .chain([drawing(&scenery.top)])
}

/// Someone on the map, by what their looks follow from.
enum Walker {
    Traveler(Party),
    Stroller(u32),
}

/// Whether something was built, and not planted.
fn is_built(key: &str) -> bool {
    let prefix = key.split(':').next();
    matches!(
        prefix,
        Some("building" | "civic" | "utility" | "depot" | "park")
    )
}

impl Show {
    /// With all that only this game has.
    pub fn rich() -> Self {
        Self {
            art: super::Catalog::rich().into(),
            ..Self::default()
        }
    }

    /// Whether a building is being finished, torn down or replaced on the map.
    pub fn is_changing(&self) -> bool {
        !self.happenings.is_empty()
    }

    fn clock(&self, city: &City, wish: &Wish) -> Clock {
        let ms = if wish.is_still {
            city.tick as f64 * TICK_MS
        } else {
            self.motion_time
        };
        Clock {
            ms,
            is_still: wish.is_still,
        }
    }

    /// Finds out what happened to buildings since they were last looked at.
    pub(super) fn notice(&mut self, objects: &[Sprite], wish: &Wish) {
        let now: HashMap<_, _> = objects.iter().map(|it| (&*it.key, it)).collect();
        let before = self.objects.iter().filter(|it| is_built(&it.sprite.key));
        let mut keys = HashSet::new();
        let mut changes = Vec::new();
        for placed in before {
            let Placed { sprite, at, .. } = placed;
            keys.insert(&*sprite.key);
            let old = || (sprite.shown(*at), self.art.height(sprite.picture));
            let change = match (sprite.work.is_some(), now.get(&*sprite.key)) {
                (true, Some(now)) if now.work.is_none() => Change::Finished,
                (true, _) => continue,
                (false, Some(now)) if now.work.is_none() => {
                    let design = |it: Picture| (it.sheet, it.slot / 4);
                    if design(now.picture) == design(sprite.picture) {
                        continue;
                    }
                    let (before, height) = old();
                    Change::Replaced { before, height }
                }
                (false, _) => {
                    let (before, height) = old();
                    Change::TornDown { before, height }
                }
            };
            changes.push((sprite.key.clone(), *at, change));
        }
        // What players build is there at once.
        let is_new =
            |it: &&Sprite| is_built(&it.key) && it.work.is_none() && !keys.contains(&*it.key);
        for sprite in objects.iter().filter(is_new) {
            let at = self.lay.logical(sprite.at);
            changes.push((sprite.key.clone(), at, Change::Finished));
        }
        if changes.len() > MOST_CHANGES {
            self.happenings.clear();
            return;
        }
        for (key, at, change) in changes {
            self.happenings.retain(|it| it.key != key);
            self.happenings.push(Happening {
                key,
                at,
                since: wish.now_ms,
                change,
            });
        }
    }

    /// Ends what is over. A building that took the place of another one is finished then.
    pub(super) fn settle(&mut self, now: f64) {
        let mut next = Vec::new();
        let count = self.happenings.len();
        self.happenings.retain(|it| {
            let is_over = it.is_over(now);
            if is_over && matches!(it.change, Change::Replaced { .. }) {
                next.push(Happening {
                    change: Change::Finished,
                    since: now,
                    ..it.clone()
                });
            }
            !is_over
        });
        self.happenings.extend(next);
        if self.happenings.len() != count {
            self.version += 1;
        }
    }

    /// Lets vehicles go on from where they are drawn now, along their lanes.
    pub(super) fn ride(&mut self, city: &City, wish: &Wish) {
        let stand = Stand {
            city,
            art: &self.art,
            turn: self.camera.turn(),
        };
        let sprites = stand.parked(&mut self.garage);
        let width = self.lay.width;
        let is_next = city.tick == self.vehicle_tick + 1;
        let is_smooth = is_next && wish.speed > 0.0 && !wish.is_still;
        let phase = self.moment.phase;
        // By their places in the garage.
        let mut before = vec![None; self.garage.len()];
        if is_smooth {
            for car in &self.vehicles {
                before[car.place] = car.ride.map(|ride| (ride, car.is_moving));
            }
        }
        let drive = |(place, sprite): (usize, Sprite)| {
            let cell = sprite.at.y.round() as usize * width + sprite.at.x.round() as usize;
            let road = city.roads().cells().get(cell).copied().flatten();
            let to = Spot::in_lane(sprite.at, sprite.heading, road, sprite.takes_outer_lane);
            let mut is_moving = false;
            let ride = before[place].map_or(Ride::standing(to), |(ride, was_moving)| {
                let is_stopping = self.has_to_brake(&sprite);
                let pace = Pace::of(is_stopping, was_moving);
                let next = Ride::next(ride.at(phase), to, pace);
                is_moving = !is_stopping && next.goes_on();
                next
            });
            Car {
                at: self.lay.logical(sprite.at),
                sprite,
                motion: None,
                ride: Some(ride),
                place,
                is_moving,
            }
        };
        let vehicles: Vec<_> = sprites.into_iter().map(drive).collect();
        for car in &vehicles {
            self.needs[car.sprite.picture.sheet as usize] = true;
        }
        self.counts.dressed_vehicles = self.garage.dressed();
        if !vehicles.is_empty() || !self.vehicles.is_empty() {
            self.version += 1;
        }
        self.vehicles = vehicles;
        self.came_from = if is_smooth {
            let travelers = self.travelers.iter();
            let places = travelers.map(|&(party, traveler)| (party, traveler.pose.at));
            places.collect()
        } else {
            HashMap::new()
        };
        self.start_tick(city, wish);
    }

    /// Vehicles that may be drawn in some part of the map during this tick. The others are most of
    /// them, and it takes long to find out where exactly they are.
    fn cars_near(&self, view: Bounds) -> impl Iterator<Item = &Car> {
        let near = view.grown(ASTRAY * TILE_WIDTH);
        self.vehicles.iter().filter(move |it| near.contains(it.at))
    }

    /// Where a vehicle is drawn after a share of the tick.
    fn spot(&self, ride: Ride, phase: f64) -> Spot {
        let spot = ride.at(phase);
        let (x, y) = (spot.at.x.round(), spot.at.y.round());
        let cell = y as usize * self.lay.width + x as usize;
        if self.controls.get(&cell) == Some(&JunctionControl::Roundabout) {
            spot.around(Point::new(x, y))
        } else {
            spot
        }
    }

    fn has_to_brake(&self, sprite: &Sprite) -> bool {
        let is_crossed = |cell| self.crossed.contains(&cell);
        sprite.is_queued || sprite.ahead.is_some_and(|it| is_crossed(it.cell))
    }

    /// Where someone on a journey is now, between two ticks.
    pub(super) fn on_the_way(&self, party: Party, pose: Pose) -> Point {
        let Some(&from) = self.came_from.get(&party) else {
            return pose.at;
        };
        let way = pose.at - from;
        // Farther than anyone gets in a tick.
        if hypot(way.x, way.y) > 0.5 {
            return pose.at;
        }
        from + way * self.moment.phase
    }

    fn passersby(&self, wish: &Wish) -> Vec<Shown> {
        if self.camera.zoom() < DETAIL_ZOOM {
            return Vec::new();
        }
        let view = self.view(wish.screen).grown(REACH / 2.0);
        let turn = self.camera.turn();
        let travelers = self.travelers.iter().filter(|_| !wish.is_still);
        let travelers = travelers.map(|&(party, traveler)| {
            let at = self.on_the_way(party, traveler.pose);
            (Walker::Traveler(party), at, traveler.pose)
        });
        let strolls = self.strolls.iter().filter(|(_, it)| it.touches(view));
        let strolls = strolls.map(|(stroll, _)| {
            let pose = stroll.pose(self.motion_time, turn);
            (Walker::Stroller(stroll.seed), pose.at, pose)
        });
        // Most are far away, and it takes longer to find out what someone wears.
        let all = travelers.chain(strolls);
        let all = all.map(|(who, at, pose)| (who, self.lay.logical(at), pose));
        let all = all.filter(|(_, at, _)| view.contains(*at)).take(CROWD);
        let shown = all.map(|(who, at, pose)| {
            let name = match who {
                Walker::Traveler(party) => format!("trip:{}", party.trip),
                Walker::Stroller(seed) => format!("stroll:{seed}"),
            };
            let (picture, dyes) = passerby(&name, pose, self.motion_time, turn);
            Shown {
                opacity: pose.opacity,
                size: PERSON,
                ..Shown::new(picture, at).dyed(dyes)
            }
        });
        shown.collect()
    }

    /// Whether something is being built or renovated on the screen.
    pub(super) fn has_works(&self, wish: &Wish) -> bool {
        let view = self.view(wish.screen);
        self.objects.iter().any(|it| {
            let is_work =
                it.sprite.work.is_some() || self.renovations.contains_key(&*it.sprite.key);
            is_work && it.bounds.touches(view)
        })
    }

    pub(super) fn has_motion(&self) -> bool {
        let is_moving = |it: &Car| it.ride.is_some_and(Ride::is_moving);
        !self.came_from.is_empty() || self.vehicles.iter().any(is_moving)
    }

    /// Draws all that moves or changes for this frame.
    pub(super) fn enliven(&mut self, city: &City, wish: &Wish) {
        let clock = self.clock(city, wish);
        self.work_time = clock.ms;
        let mut scenes = HashMap::new();
        let mut alone: HashSet<_> = self.happenings.iter().map(|it| &*it.key).collect();
        for (position, placed) in self.objects.iter().enumerate() {
            let Placed { sprite, at, .. } = placed;
            alone.remove(&*sprite.key);
            if !placed.is_visible || !self.has(sprite.picture.sheet) {
                continue;
            }
            let happening = self.happenings.iter().find(|it| it.key == sprite.key);
            let (shown, height) = (sprite.shown(*at), self.art.height(sprite.picture));
            let scenery = if let Some(happening) = happening {
                happening.draw(wish.now_ms, Some((shown, height)))
            } else if let Some(work) = &sprite.work {
                work.draw(&sprite.key, *at, clock)
            } else if let Some(renovation) = self.renovations.get(&*sprite.key) {
                renovation.draw(&sprite.key, shown, height, clock)
            } else {
                continue;
            };
            scenes.insert(position, scenery);
        }
        let alone = self.happenings.iter().filter(|it| alone.contains(&*it.key));
        let mut loose: Vec<_> = alone
            .map(|it| Loose {
                y: it.at.y,
                thing: Thing::Scenery(it.draw(wish.now_ms, None), it.at),
            })
            .collect();
        let people = self.passersby(wish).into_iter();
        loose.extend(people.map(|it| Loose::moving(it, Drawing::default())));
        let cars = self.cars_on(wish);
        loose.extend(self.traffic(&cars, wish));
        loose.extend(self.posts(wish));
        loose.sort_by(|a, b| a.y.total_cmp(&b.y));
        let glows = self.lights_on_the_ground(&cars, wish);
        (self.scenes, self.loose, self.glows) = (scenes, loose, glows);
    }

    /// Street lamps on the screen.
    fn posts(&self, wish: &Wish) -> Vec<Loose> {
        if self.camera.zoom() < DETAIL_ZOOM {
            return Vec::new();
        }
        let view = self.view(wish.screen).grown(REACH);
        let near = |(position, post): (usize, &Post)| {
            view.contains(post.at).then_some(Loose {
                y: post.at.y,
                thing: Thing::Post(position),
            })
        };
        let posts = self.street_lamps.iter().enumerate();
        posts.filter_map(near).collect()
    }

    fn are_lamps_on(&self) -> bool {
        self.daylight().lamps > 0.0
    }

    /// Vehicles whose lights may reach the screen, with where they are drawn now.
    fn cars_on(&self, wish: &Wish) -> Vec<(&Car, Spot, Point)> {
        let view = self.view(wish.screen).grown(2.0 * REACH);
        let cars = self.cars_near(view).filter_map(|car| {
            let spot = self.spot(car.ride?, self.moment.phase);
            let at = self.lay.logical(spot.at);
            view.contains(at).then_some((car, spot, at))
        });
        cars.collect()
    }

    fn lights_on_the_ground(&self, cars: &[(&Car, Spot, Point)], wish: &Wish) -> Vec<Glow> {
        if !self.are_lamps_on() {
            return Vec::new();
        }
        // As far as the light of a lamp reaches.
        let view = self.view(wish.screen).grown(2.0 * REACH);
        let pools = self.street_lamps.iter().map(|it| it.pool);
        let mut all: Vec<_> = pools.filter(|it| view.contains(it.at)).collect();
        if self.camera.zoom() >= DETAIL_ZOOM {
            for &(car, spot, _) in cars {
                let picture = car.sprite.picture;
                if self.has(picture.sheet) {
                    all.extend(rides::headlights(spot, picture, self.lay));
                }
            }
        }
        all
    }

    fn traffic(&self, cars: &[(&Car, Spot, Point)], wish: &Wish) -> Vec<Loose> {
        let view = self.view(wish.screen).grown(REACH);
        let turn = self.camera.turn();
        let has_details = self.camera.zoom() >= DETAIL_ZOOM;
        let cars = cars.iter().filter(|(.., at)| view.contains(*at));
        let cars = cars.map(|&(car, spot, at)| {
            let sprite = &car.sprite;
            let picture = Picture {
                slot: sprite.picture.slot + spot.angle(turn),
                ..sprite.picture
            };
            let mut lights = Drawing::default();
            if has_details && self.has(picture.sheet) {
                if self.has_to_brake(sprite) {
                    rides::brake_lights(spot, picture, self.lay, &mut lights);
                }
                if let Rig::Beacon(beacon) = sprite.rig {
                    let frame = self.moment.beacons.flatten();
                    rides::beacon((beacon, frame), spot, picture, self.lay, &mut lights);
                }
            }
            let shown = Shown {
                size: VEHICLE,
                ..Shown::new(picture, at).looking(sprite.look)
            };
            Loose::moving(shown, lights)
        });
        cars.collect()
    }

    /// Whether the lights of a vehicle flash on the screen.
    pub(super) fn is_lit(&self, car: &Car, wish: &Wish, phase: f64) -> bool {
        let near = self.view(wish.screen).grown(LIGHT_REACH);
        let at = |ride: Ride| self.lay.logical(self.spot(ride, phase).at);
        matches!(car.sprite.rig, Rig::Beacon(_)) && car.ride.is_some_and(|it| near.contains(at(it)))
    }

    /// Roads, lots and shadows.
    pub(super) fn lay_out<'a>(&'a self, placed: &'a Placed, is_shadow: bool) -> Part<'a> {
        if !self.art.is_rich() {
            return Part::Picture(placed.sprite.picture, placed.at, 1.0);
        }
        let Placed { sprite, at, .. } = placed;
        let shown = sprite.shown(*at);
        let Some(work) = &sprite.work else {
            return Part::Shown(shown);
        };
        let what = if is_shadow {
            Picture::shadow
        } else {
            Picture::lot
        };
        let stage = work.below(what).position(|it| it == sprite.picture);
        let opacity = stage.map_or(1.0, |it| work.laid(it, is_shadow, self.work_time));
        Part::Shown(Shown { opacity, ..shown })
    }

    /// The objects with all that is between them, from back to front.
    pub(super) fn stand_out(&self) -> Vec<Part<'_>> {
        let mut all = Vec::new();
        let mut loose = self.loose.iter().peekable();
        for (position, placed) in self.objects.iter().enumerate() {
            while let Some(it) = loose.next_if(|it| it.y < placed.at.y) {
                it.draw(self, &mut all);
            }
            if !placed.is_visible {
                continue;
            }
            let sprite = &placed.sprite;
            if !self.has(sprite.picture.sheet) {
                // Empty while the picture is loading.
                all.push(Part::Drawing(&placed.block, placed.at, 1.0));
                continue;
            }
            match self.scenes.get(&position) {
                Some(scenery) => all.extend(parts(scenery, placed.at, self)),
                None => all.push(Part::Shown(sprite.shown(placed.at))),
            }
            let has_rig = sprite.work.as_ref();
            if has_rig.is_none_or(|it| it.has_hook(self.work_time)) {
                let rig = &self.rigs[position];
                all.push(match sprite.rig {
                    Rig::Lamps => Part::Bright(rig, placed.at, super::SCALE),
                    _ => Part::Drawing(rig, placed.at, super::SCALE),
                });
            }
        }
        loose.for_each(|it| it.draw(self, &mut all));
        all
    }

    /// Who is renovating, found anew only when that changed.
    pub(super) fn follow_renovations(&mut self, city: &City) {
        let renovations = Stand {
            city,
            art: &self.art,
            turn: self.camera.turn(),
        }
        .renovations();
        if renovations != self.renovations {
            self.renovations = renovations;
            self.version += 1;
        }
        if !self.renovations.is_empty() {
            self.needs[Sheet::People as usize] = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::daylight::{Daylight, Lamp, hour};
    use super::super::super::mesh::Kept;
    use super::super::super::palette::Colors;
    use super::super::super::works::Work;
    use super::super::Basis;
    use super::*;

    fn wish(now_ms: f64, tick_share: f64) -> Wish<'static> {
        Wish {
            overlay: None,
            colors: Colors::Usual,
            parcel: None,
            selected: None,
            path: &[],
            speed: 1.0,
            tick_share,
            now_ms,
            is_still: false,
            screen: Point::new(4000.0, 3000.0),
            edits: 0,
        }
    }

    fn living() -> City {
        City::living().ok().expect("a city")
    }

    fn rich(city: &City) -> Show {
        let mut show = Show::rich();
        show.camera.zoom_by(1.0, Point::default());
        show.update(city, &wish(0.0, 0.0));
        show
    }

    #[test]
    fn it_shows_the_same_things_as_the_reference() {
        let city = living();
        let (mut plain, rich) = (Show::default(), rich(&city));
        plain.update(&city, &wish(0.0, 0.0));
        let keys = |show: &Show| {
            let objects = show.objects.iter().map(|it| it.sprite.key.clone());
            let vehicles = show.vehicles.iter().map(|it| it.sprite.key.clone());
            let mut all: Vec<_> = objects.chain(vehicles).collect();
            all.sort();
            all
        };
        let mut shown = keys(&rich);
        let count = shown.len();
        shown.retain(|it| !it.starts_with("tree:median:"));
        assert!(shown.len() < count, "no trees on avenues");
        assert!(keys(&plain).len() > 100);
        assert_eq!(keys(&plain), shown);
        assert_eq!(plain.travelers.len(), rich.travelers.len());
        assert_eq!(plain.strolls.len(), rich.strolls.len());
    }

    #[test]
    fn vehicles_and_people_go_on_between_ticks() {
        let mut city = living();
        let mut show = rich(&city);
        let (mut turned, mut driven, mut walked) = (0, 0, 0);
        for tick in 1..60 {
            let ends = |show: &Show| {
                let all = show.vehicles.iter();
                let all = all
                    .filter_map(|it| Some((it.sprite.key.clone(), it.ride?.at(show.moment.phase))));
                all.collect::<HashMap<_, _>>()
            };
            // The last tick is almost over.
            let now = f64::from(tick) * TICK_MS;
            show.update(&city, &wish(now - 1.0, 1.0));
            let before = ends(&show);
            assert!(city.step().is_ok());
            show.update(&city, &wish(now, 0.0));
            for car in &show.vehicles {
                let ride = car.ride.expect("a way");
                let Some(before) = before.get(&car.sprite.key) else {
                    continue;
                };
                let start = ride.at(0.0);
                let gap = start.at - before.at;
                if ride.is_moving() {
                    assert!(hypot(gap.x, gap.y) < 1e-9, "{}", car.sprite.key);
                    driven += 1;
                    turned += usize::from(start.angle(0) != ride.at(1.0).angle(0));
                }
            }
            walked += show.came_from.len();
        }
        assert!(driven > 20, "{driven}");
        assert!(turned > 0);
        assert!(walked > 0);
    }

    #[test]
    fn a_tick_does_not_work_out_again_how_vehicles_look() {
        let mut city = living();
        let mut show = rich(&city);
        let (mut keys, mut seen) = (HashSet::new(), 0);
        for tick in 1..60 {
            assert!(city.step().is_ok());
            show.update(&city, &wish(f64::from(tick) * TICK_MS, 0.0));
            keys.extend(show.vehicles.iter().map(|it| it.sprite.key.clone()));
            seen += show.vehicles.len();
        }
        let dressed = show.counts().dressed_vehicles;
        assert!(dressed >= keys.len());
        assert!(dressed * 4 < seen, "{dressed} times for {seen}");
    }

    #[test]
    fn no_vehicle_on_the_screen_is_left_out() {
        let mut city = living();
        let mut show = rich(&city);
        let (mut near, mut far) = (0, 0);
        for tick in 1..60 {
            assert!(city.step().is_ok());
            show.update(&city, &wish(f64::from(tick) * TICK_MS, 0.0));
            for x in 0..show.lay.width / 8 {
                // A small screen in many places.
                let at = Point::new(x as f64 * 8.0, show.lay.height as f64 / 2.0);
                let at = show.lay.logical(at);
                let view = Bounds { from: at, to: at }.grown(60.0);
                let keys = show.cars_near(view).map(|it| &*it.sprite.key);
                let keys: HashSet<_> = keys.collect();
                for car in &show.vehicles {
                    let is_seen = [0.0, 0.2, 0.4, 0.6, 0.8, 1.0].iter().any(|&phase| {
                        let spot = show.spot(car.ride.expect("a way"), phase);
                        view.contains(show.lay.logical(spot.at))
                    });
                    assert!(!is_seen || keys.contains(&*car.sprite.key));
                    near += usize::from(is_seen);
                    far += usize::from(!keys.contains(&*car.sprite.key));
                }
            }
        }
        assert!(near > 20 && far > 20, "{near} {far}");
    }

    #[test]
    fn lamps_shine_only_at_night() {
        let mut city = living();
        let mut show = rich(&city);
        // The camera sees all of the town.
        let screen = wish(0.0, 0.0).screen;
        let middle = Point::new(show.lay.width as f64, show.lay.height as f64) * 0.5;
        show.camera.focus_on(middle, show.lay, screen * 0.5, None);
        let glows = |show: &Show| {
            let parts = show.frame().into_iter();
            let glows = parts.filter_map(|it| match it {
                Part::Glows(glows) => Some(glows.len()),
                _ => None,
            });
            glows.sum::<usize>()
        };
        assert!(!show.street_lamps.is_empty());
        show.has_nights = true;
        show.update(&city, &wish(1.0, 0.0));
        assert_eq!(show.daylight().ambient, [1.0; 3]);
        assert_eq!(glows(&show), 0);
        while hour(city.tick) < 22.0 {
            assert!(city.step().is_ok());
        }
        show.update(&city, &wish(2.0, 0.0));
        assert_eq!(show.daylight().lamps, 1.0);
        assert!(glows(&show) > 10, "{}", glows(&show));
        // With a layer on top, or if the player wants it.
        show.has_nights = false;
        assert!(show.update(&city, &wish(3.0, 0.0)));
        assert_eq!(show.daylight(), Daylight::NOON);
        assert_eq!(glows(&show), 0);
    }

    #[test]
    fn lamps_look_the_same_by_day_and_night() {
        let city = living();
        let show = rich(&city);
        let lamps = Lamp::all(&city, show.lay);
        assert!(lamps.len() > 10);
        assert_eq!(lamps.len(), show.street_lamps.len());
        for (lamp, post) in lamps.iter().zip(&show.street_lamps) {
            let [foot, shine] = lamp.draw(show.lay);
            assert_eq!(post.post, Kept::of(foot));
            assert_eq!(post.shine, Kept::bright(shine));
            assert_eq!(post.at, show.lay.logical(lamp.at));
            assert_eq!(post.halo, [lamp.halo(show.lay)]);
            assert_eq!(post.pool, lamp.pool(show.lay));
        }
    }

    #[test]
    fn a_crash_changes_only_the_signs_and_looks_as_if_all_was_built_anew() {
        let mut city = living();
        let mut show = rich(&city);
        let (mut crashes, mut changes) = (city.crash_markers(), 0);
        for tick in 1..600 {
            assert!(city.step().is_ok());
            let rebuilds = show.counts().object_rebuilds;
            let before = show.basis.clone().expect("a basis");
            show.update(&city, &wish(f64::from(tick) * TICK_MS, 0.0));
            let now = city.crash_markers();
            if now == crashes {
                continue;
            }
            crashes = now;
            let basis = show.basis.clone().expect("a basis");
            let is_only_crash = Basis {
                crashes: basis.crashes.clone(),
                ..before
            } == basis;
            if is_only_crash {
                assert_eq!(show.counts().object_rebuilds, rebuilds);
                changes += 1;
            }
            let new = rich(&city);
            let sprites = |all: &[Placed]| all.iter().map(|it| it.sprite.clone()).collect();
            let all = |show: &Show| -> [Vec<Sprite>; 3] {
                [&show.objects, &show.lots, &show.shadows].map(|it| sprites(it))
            };
            assert_eq!(all(&show), all(&new));
            let rows = |show: &Show| show.objects.iter().map(|it| it.row).collect::<Vec<_>>();
            assert_eq!(rows(&show), rows(&new));
            let places = |show: &Show| show.objects.iter().map(|it| it.at).collect::<Vec<_>>();
            assert_eq!(places(&show), places(&new));
            assert_eq!(show.strolls.len(), new.strolls.len());
        }
        assert!(changes > 1, "{changes}");
    }

    /// The position of a house and its key.
    fn a_house(show: &Show) -> (usize, std::rc::Rc<str>) {
        let mut objects = show.objects.iter().map(|it| &it.sprite);
        let at = objects.position(|it| it.key.starts_with("building:"));
        let at = at.expect("a house");
        (at, show.objects[at].sprite.key.clone())
    }

    #[test]
    fn changes_of_buildings_are_noticed() {
        let city = living();
        let mut show = rich(&city);
        let (at, key) = a_house(&show);
        let all: Vec<_> = show.objects.iter().map(|it| it.sprite.clone()).collect();
        show.notice(&all, &wish(5.0, 0.0));
        assert_eq!(show.happenings, []);

        let mut without = all.clone();
        without.remove(at);
        show.notice(&without, &wish(5.0, 0.0));
        let [happening] = &show.happenings[..] else {
            panic!("{:?}", show.happenings);
        };
        assert_eq!((&happening.key, happening.since), (&key, 5.0));
        assert!(matches!(happening.change, Change::TornDown { .. }));

        let mut other = all.clone();
        other[at].picture.slot ^= 4;
        show.notice(&other, &wish(6.0, 0.0));
        assert_eq!(show.happenings.len(), 1);
        assert!(matches!(show.happenings[0].change, Change::Replaced { .. }));
        show.settle(1e4);
        assert_eq!(show.happenings[0].change, Change::Finished);
        assert_eq!(show.happenings[0].since, 1e4);
        show.settle(2e4);
        assert_eq!(show.happenings, []);

        let picture = all[at].picture;
        show.objects[at].sprite.work = Some(Box::new(Work {
            stages: [picture; 4],
            finished: picture,
            dyes: [0; 3],
            start: 0.0,
            end: 1.0,
            has_crane: false,
            heights: [1.0; 5],
        }));
        show.notice(&all, &wish(7.0, 0.0));
        assert_eq!(show.happenings.len(), 1);
        assert_eq!(show.happenings[0].change, Change::Finished);

        // Nobody could follow all of that at once.
        show.notice(&[], &wish(8.0, 0.0));
        assert_eq!(show.happenings, []);
    }
}
