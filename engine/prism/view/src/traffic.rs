//! Vehicles that go on between ticks, along the lanes of the flat map.

use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::rc::Rc;

use prism_city::city::City;
use prism_game::scene::art::Catalog;
use prism_game::scene::camera::Point;
use prism_game::scene::extras::VEHICLE;
use prism_game::scene::motion::Pace;
use prism_game::scene::rides::{Ride, Spot};
use prism_game::scene::sprites::Stand;
use prism_game::scene::street_life::{JunctionControl, controls};
use prism_models::Shelf;

use crate::land::Land;
use crate::on_ground;
use crate::stage::{Thing, thing};

/// Slow pictures may miss a few ticks. After more, vehicles are just somewhere else.
const MOST_TICKS: u64 = 4;

/// Vehicles on streets do not get farther in a tick. The city puts buses at their stops
/// beside the street at once, so they need some ticks here to drive there and back.
const FARTHEST: f64 = 0.5;

struct Vehicle {
    key: Rc<str>,
    ride: Ride,
    /// Where the city has it.
    goal: Spot,
    /// How it looks, wherever it is.
    look: Thing,
}

/// All vehicles, from where they were to where they are after the last tick.
#[derive(Default)]
pub struct Traffic {
    vehicles: Vec<Vehicle>,
    tick: u64,
    /// How many ticks the rides take.
    ticks: u64,
    /// The cells of roundabouts.
    islands: HashSet<usize>,
}

impl Traffic {
    /// Lets vehicles go on to where they are now.
    pub fn follow(&mut self, city: &City, art: &Catalog, shelf: &Shelf, land: &Land) {
        let width = land.size().0;
        let passed = city.tick.checked_sub(self.tick);
        // Something else changed, as when the player builds.
        let is_same_tick = passed == Some(0);
        let is_next = passed.is_some_and(|it| (1..=MOST_TICKS).contains(&it));
        if !is_same_tick {
            self.ticks = passed.filter(|_| is_next).unwrap_or(1);
        }
        self.tick = city.tick;
        let islands = controls(city).into_iter();
        let islands = islands.filter(|(_, it)| *it == JunctionControl::Roundabout);
        self.islands = islands.map(|(cell, _)| cell).collect();
        let crossed: HashSet<usize> = city.travel().crossings(city.tick).collect();
        let before = std::mem::take(&mut self.vehicles).into_iter();
        let before: HashMap<_, _> = before.map(|it| (it.key, (it.ride, it.goal))).collect();
        let stand = Stand { city, art, turn: 0 };
        let vehicles = stand.vehicles().into_iter().filter_map(|it| {
            let found = shelf.find(it.picture)?;
            let cell = land.cell_at(on_ground(it.at.x, it.at.y));
            let road = cell.and_then(|(x, y)| city.roads().cells()[y * width + x]);
            let goal = Spot::in_lane(it.at, it.heading, road, it.takes_outer_lane);
            let ride = match before.get(&it.key) {
                Some(&(ride, last)) if is_same_tick && last.at == goal.at => ride,
                Some((ride, _)) if is_next => {
                    let is_crossed = it.ahead.is_some_and(|it| crossed.contains(&it.cell));
                    let pace = Pace::of(it.is_queued || is_crossed, ride.goes_on());
                    let from = ride.at(1.0);
                    let to = goal.within(from, FARTHEST * self.ticks as f64);
                    Ride::next(from, to, pace)
                }
                _ => Ride::standing(goal),
            };
            let mut look = thing(&it, found.model, 0.0, land);
            look.size *= VEHICLE as f32;
            Some(Vehicle {
                key: it.key,
                ride,
                goal,
                look,
            })
        });
        self.vehicles = vehicles.collect();
    }

    /// Where all are after a share of the last tick.
    pub fn now(&self, share: f64, land: &Land) -> Vec<Thing> {
        let ticks = self.ticks.max(1) as f64;
        let share = (ticks - 1.0 + share) / ticks;
        let vehicles = self.vehicles.iter();
        let things = vehicles.map(|it| {
            let mut spot = it.ride.at(share);
            let at = on_ground(spot.at.x, spot.at.y);
            if let Some((x, y)) = land.cell_at(at)
                && self.islands.contains(&(y * land.size().0 + x))
            {
                spot = spot.around(Point::new(x as f64, y as f64));
            }
            let at = on_ground(spot.at.x, spot.at.y);
            Thing {
                at: at.extend(land.floor(at)),
                turn: (-spot.facing as f32).rem_euclid(TAU),
                ..it.look
            }
        });
        things.collect()
    }

    /// The names of all, in the same order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.vehicles.iter().map(|it| &*it.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn towns() -> Vec<City> {
        let lines = include_str!("../../game/tests/saves/towns.jsonl").lines();
        let towns = lines.map(|line| {
            let town: serde_json::Value = serde_json::from_str(line).expect("JSON");
            City::load(town["save"].to_string().as_bytes()).expect("a good save")
        });
        towns.collect()
    }

    #[test]
    fn vehicles_drive_on_the_right_and_nothing_changes_the_city() {
        let (art, mut count) = (Catalog::rich(), 0);
        let shelf = Shelf::new(&art);
        // Few drive at a time, so they are seen three times.
        let times = towns().into_iter().flat_map(|mut city| {
            (0..3).map(move |_| {
                for _ in 0..60 {
                    city.step().expect("a good tick");
                }
                city.clone()
            })
        });
        for city in times {
            let before = serde_json::to_string(&city.saved()).expect("JSON");
            let land = Land::of(&city, 1.5);
            let mut traffic = Traffic::default();
            traffic.follow(&city, &art, &shelf, &land);
            let things = traffic.now(1.0, &land);
            assert_eq!(
                things,
                traffic.now(0.3, &land),
                "nobody knows where they were"
            );
            let stand = Stand {
                city: &city,
                art: &art,
                turn: 0,
            };
            for (sprite, thing) in stand.vehicles().iter().zip(&things) {
                let (dx, dy) = sprite.heading;
                let way = on_ground(dx, dy);
                if way.x != 0.0 && way.y != 0.0 {
                    continue;
                }
                let aside = thing.at.truncate() - on_ground(sprite.at.x, sprite.at.y);
                assert!(way.perp_dot(aside) < 0.0, "{} is on the left", sprite.key);
                let ahead = glam::Vec2::from_angle(thing.turn);
                assert!(ahead.dot(way) > 0.9, "{} looks back", sprite.key);
                count += 1;
            }
            let after = serde_json::to_string(&city.saved()).expect("JSON");
            assert!(before == after);
        }
        assert!(count > 20, "{count}");
    }

    /// Drives with some pictures per tick and some ticks per picture, and returns how far
    /// vehicles got and how far the longest step between two pictures was.
    fn drive(pictures: u32, ticks: u64) -> (f32, f32) {
        let art = Catalog::rich();
        let shelf = Shelf::new(&art);
        let (mut far, mut longest) = (0.0, 0.0_f32);
        for mut city in towns() {
            let land = Land::of(&city, 1.5);
            let mut traffic = Traffic::default();
            traffic.follow(&city, &art, &shelf, &land);
            let mut last: HashMap<String, Thing> = HashMap::new();
            for _ in 0..80 {
                for _ in 0..ticks {
                    city.step().expect("a good tick");
                }
                traffic.follow(&city, &art, &shelf, &land);
                for picture in 0..pictures {
                    let share = f64::from(picture) / f64::from(pictures);
                    let mut now = HashMap::new();
                    for (name, thing) in traffic.names().zip(traffic.now(share, &land)) {
                        assert_eq!(thing.at.z, land.floor(thing.at.truncate()));
                        if let Some(last) = last.get(name) {
                            let step = (thing.at - last.at).truncate().length();
                            // Those that finish one trip and start another are elsewhere.
                            if step < 1.0 {
                                far += step;
                                longest = longest.max(step);
                            }
                        }
                        now.insert(name.to_owned(), thing);
                    }
                    last = now;
                }
            }
        }
        (far, longest)
    }

    #[test]
    fn vehicles_glide_from_tick_to_tick() {
        let (far, longest) = drive(6, 1);
        assert!(far > 100.0, "{far}");
        assert!(longest < 0.2, "{longest}");
        // Slow pictures at a high speed: longer steps, but nobody stops or jumps.
        let (skipped, longest) = drive(1, 2);
        assert!(skipped > far, "{skipped} {far}");
        assert!(longest < 1.0, "{longest}");
    }

    #[test]
    fn building_does_not_move_vehicles() {
        let art = Catalog::rich();
        let shelf = Shelf::new(&art);
        for mut city in towns() {
            let land = Land::of(&city, 1.5);
            let mut traffic = Traffic::default();
            for _ in 0..30 {
                city.step().expect("a good tick");
                traffic.follow(&city, &art, &shelf, &land);
            }
            let before = traffic.now(0.4, &land);
            traffic.follow(&city, &art, &shelf, &land);
            assert_eq!(before, traffic.now(0.4, &land));
        }
    }
}
