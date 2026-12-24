//! What brings the map to life: vehicles and people that move without steps, and buildings
//! that grow, vanish and change.

use std::collections::{HashMap, HashSet};

use prism_city::city::City;
use prism_domain::math::hypot;

use super::super::art::{Picture, Sheet, visual_hash};
use super::super::camera::Point;
use super::super::daylight::{Glow, Lamp};
use super::super::drawing::Drawing;
use super::super::extras::{PERSON, VEHICLE, passerby};
use super::super::look::Shown;
use super::super::rides::{self, Ride, Spot};
use super::super::sprites::{Rig, Sprite, Stand};
use super::super::street_life::{JunctionControl, Party, Pose};
use super::super::works::{Change, Clock, Happening, Scenery};
use super::{Car, DETAIL_ZOOM, LIGHT_REACH, Pace, Part, Placed, Show, TICK_MS, Wish};

/// The most people that are drawn at once.
const CROWD: usize = 160;
/// When more buildings change at once, as after a jump in time, nobody could follow.
const MOST_CHANGES: usize = 40;
/// How far off the screen something can still be seen, for all that moves.
const REACH: f64 = 40.0;

/// Something between the objects, by how far in front it is.
#[derive(Clone, Debug)]
pub(super) struct Loose {
    y: f64,
    scenery: Scenery,
    /// Where the drawings of the scenery start.
    at: Point,
}

impl Loose {
    fn moving(shown: Shown, lights: Drawing) -> Self {
        Self {
            y: shown.at.y,
            scenery: Scenery {
                shown: vec![shown],
                lamps: lights,
                ..Scenery::default()
            },
            at: Point::default(),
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
        let sprites = stand.vehicles();
        let width = self.lay.width;
        let is_next = city.tick == self.vehicle_tick + 1;
        let is_smooth = is_next && wish.speed > 0.0 && !wish.is_still;
        let phase = self.moment.phase;
        let before: HashMap<_, _> = self
            .vehicles
            .iter()
            .filter_map(|it| Some((&*it.sprite.key, it.ride?)))
            .collect();
        let mut moving = HashSet::new();
        let shown: Vec<_> = sprites.iter().map(|it| it.picture).collect();
        let mut drive = |sprite: Sprite| {
            let cell = sprite.at.y.round() as usize * width + sprite.at.x.round() as usize;
            let road = city.roads().cells().get(cell).copied().flatten();
            let to = Spot::in_lane(sprite.at, sprite.heading, road, is_outer(&sprite));
            let from = before.get(&*sprite.key).filter(|_| is_smooth);
            let ride = from.map_or(Ride::standing(to), |ride| {
                let is_stopping = self.has_to_brake(&sprite);
                let pace = if is_stopping {
                    Pace::Braking
                } else if self.moving.contains(&sprite.key) {
                    Pace::Steady
                } else {
                    Pace::PullingAway
                };
                let next = Ride::next(ride.at(phase), to, pace);
                if !is_stopping && next.goes_on() {
                    moving.insert(sprite.key.clone());
                }
                next
            });
            Car {
                at: self.lay.logical(sprite.at),
                sprite,
                motion: None,
                ride: Some(ride),
            }
        };
        let vehicles: Vec<_> = sprites.into_iter().map(&mut drive).collect();
        drop(before);
        self.need(shown);
        if !vehicles.is_empty() || !self.vehicles.is_empty() {
            self.version += 1;
        }
        self.vehicles = vehicles;
        self.moving = moving;
        self.came_from = if is_smooth {
            let travelers = self.travelers.iter();
            let places = travelers.map(|&(party, traveler)| (party, traveler.pose.at));
            places.collect()
        } else {
            HashMap::new()
        };
        self.start_tick(city, wish);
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
        let shown = |name: String, at: Point, pose: Pose| {
            let (picture, dyes) = passerby(&name, pose, self.motion_time, turn);
            Shown {
                opacity: pose.opacity,
                size: PERSON,
                ..Shown::new(picture, self.lay.logical(at)).dyed(dyes)
            }
        };
        let travelers = self.travelers.iter().filter(|_| !wish.is_still);
        let travelers = travelers.map(|&(party, traveler)| {
            let at = self.on_the_way(party, traveler.pose);
            shown(format!("trip:{}", party.trip), at, traveler.pose)
        });
        let strolls = self.strolls.iter().filter(|(_, it)| it.touches(view));
        let strolls = strolls.map(|(stroll, _)| {
            let pose = stroll.pose(self.motion_time, turn);
            shown(format!("stroll:{}", stroll.seed), pose.at, pose)
        });
        let all = travelers.chain(strolls);
        all.filter(|it| view.contains(it.at)).take(CROWD).collect()
    }

    /// Whether something is being built or renovated on the screen.
    pub(super) fn has_works(&self, wish: &Wish) -> bool {
        let view = self.view(wish.screen);
        self.objects.iter().any(|it| {
            let is_work = it.sprite.work.is_some() || self.renovations.contains_key(&it.sprite.key);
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
            } else if let Some(renovation) = self.renovations.get(&sprite.key) {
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
                scenery: it.draw(wish.now_ms, None),
                at: it.at,
            })
            .collect();
        let people = self.passersby(wish).into_iter();
        loose.extend(people.map(|it| Loose::moving(it, Drawing::default())));
        loose.extend(self.traffic(wish));
        loose.extend(self.posts(wish));
        loose.sort_by(|a, b| a.y.total_cmp(&b.y));
        self.glows = self.lights_on_the_ground(wish);
        (self.scenes, self.loose) = (scenes, loose);
    }

    /// Street lamps on the screen.
    fn posts(&self, wish: &Wish) -> Vec<Loose> {
        if self.camera.zoom() < DETAIL_ZOOM {
            return Vec::new();
        }
        let (view, is_on) = (self.view(wish.screen).grown(REACH), self.are_lamps_on());
        let post = |lamp: &Lamp| {
            let at = self.lay.logical(lamp.at);
            view.contains(at).then(|| {
                let [post, shine] = lamp.draw(self.lay);
                Loose {
                    y: at.y,
                    scenery: Scenery {
                        front: post,
                        lamps: if is_on { shine } else { Drawing::default() },
                        glows: is_on.then(|| lamp.halo(self.lay)).into_iter().collect(),
                        ..Scenery::default()
                    },
                    at: Point::default(),
                }
            })
        };
        self.street_lamps.iter().filter_map(post).collect()
    }

    fn are_lamps_on(&self) -> bool {
        self.daylight().lamps > 0.0
    }

    fn lights_on_the_ground(&self, wish: &Wish) -> Vec<Glow> {
        if !self.are_lamps_on() {
            return Vec::new();
        }
        // As far as the light of a lamp reaches.
        let view = self.view(wish.screen).grown(2.0 * REACH);
        let pools = self.street_lamps.iter().map(|it| it.pool(self.lay));
        let mut all: Vec<_> = pools.filter(|it| view.contains(it.at)).collect();
        if self.camera.zoom() >= DETAIL_ZOOM {
            for car in &self.vehicles {
                let Some(ride) = car.ride.filter(|_| self.has(car.sprite.picture.sheet)) else {
                    continue;
                };
                let spot = self.spot(ride, self.moment.phase);
                if view.contains(self.lay.logical(spot.at)) {
                    all.extend(rides::headlights(spot, car.sprite.picture, self.lay));
                }
            }
        }
        all
    }

    fn traffic(&self, wish: &Wish) -> Vec<Loose> {
        let view = self.view(wish.screen).grown(REACH);
        let (turn, phase) = (self.camera.turn(), self.moment.phase);
        let has_details = self.camera.zoom() >= DETAIL_ZOOM;
        let cars = self.vehicles.iter().filter_map(|car| {
            let (sprite, spot) = (&car.sprite, self.spot(car.ride?, phase));
            let at = self.lay.logical(spot.at);
            if !view.contains(at) {
                return None;
            }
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
            Some(Loose::moving(shown, lights))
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
                all.extend(parts(&it.scenery, it.at, self));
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
        all.extend(loose.flat_map(|it| parts(&it.scenery, it.at, self)));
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

/// Whether it takes the lane at the curb of an avenue: all large vehicles and half of the
/// cars.
fn is_outer(sprite: &Sprite) -> bool {
    let is_car = sprite.picture.sheet == Sheet::Traffic;
    !is_car || visual_hash(&format!("lane|{}", sprite.key)).is_multiple_of(2)
}

#[cfg(test)]
mod tests {
    use super::super::super::daylight::{Daylight, hour};
    use super::super::super::works::Work;
    use super::*;

    fn wish(now_ms: f64, tick_share: f64) -> Wish<'static> {
        Wish {
            overlay: None,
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

    /// The position of a house and its key.
    fn a_house(show: &Show) -> (usize, String) {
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
