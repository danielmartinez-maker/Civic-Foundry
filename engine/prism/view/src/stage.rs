//! What stands and drives in the city, with the designs and colors of the flat map.

use std::f32::consts::TAU;

use glam::Vec3;
use prism_city::city::City;
use prism_game::scene::art::{Catalog, Sheet, visual_hash};
use prism_game::scene::extras::VEHICLE;
use prism_game::scene::look::Dyes;
use prism_game::scene::rides::Spot;
use prism_game::scene::sprites::{Sprite, Stand};
use prism_models::Shelf;

use crate::land::Land;
use crate::on_ground;

/// One model somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    /// Its number on the [`Shelf`].
    pub model: usize,
    pub at: Vec3,
    /// Counterclockwise from how it was modeled.
    pub turn: f32,
    pub size: f32,
    pub dyes: Dyes,
    /// Multiplies its colors.
    pub tint: u32,
    /// Between 0 and 1, so that things of the same kind differ a little.
    pub seed: f32,
}

/// All buildings, plants and other things that do not move.
pub fn standing(city: &City, art: &Catalog, shelf: &Shelf, land: &Land) -> Vec<Thing> {
    let stand = Stand { city, art, turn: 0 };
    let objects = stand.objects();
    let things = objects.iter().filter_map(|it| {
        let found = shelf.find(it.picture)?;
        Some(thing(it, found.model, -found.turn * TAU, land))
    });
    things.collect()
}

/// All vehicles where they are after the last tick.
pub fn driving(city: &City, art: &Catalog, shelf: &Shelf, land: &Land) -> Vec<Thing> {
    let stand = Stand { city, art, turn: 0 };
    let vehicles = stand.vehicles();
    let things = vehicles.iter().filter_map(|it| {
        let found = shelf.find(it.picture)?;
        let cell = land.cell_at(on_ground(it.at.x, it.at.y));
        let road = cell.and_then(|(x, y)| city.roads().cells()[y * land.size().0 + x]);
        let spot = Spot::in_lane(it.at, it.heading, road, is_outer(it));
        let mut thing = thing(it, found.model, -spot.facing as f32, land);
        let at = on_ground(spot.at.x, spot.at.y);
        thing.at = at.extend(land.height(at));
        thing.size *= VEHICLE as f32;
        Some(thing)
    });
    things.collect()
}

/// Which of two lanes a vehicle takes, as on the flat map.
fn is_outer(sprite: &Sprite) -> bool {
    let is_car = sprite.picture.sheet == Sheet::Traffic;
    !is_car || visual_hash(&format!("lane|{}", sprite.key)).is_multiple_of(2)
}

fn thing(sprite: &Sprite, model: usize, turn: f32, land: &Land) -> Thing {
    let at = on_ground(sprite.at.x, sprite.at.y);
    Thing {
        model,
        at: at.extend(land.height(at)),
        turn: turn.rem_euclid(TAU),
        size: sprite.look.size as f32,
        dyes: sprite.look.dyes,
        tint: sprite.look.tint,
        seed: visual_hash(&format!("seed|{}", sprite.key)) as f32 / u32::MAX as f32,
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
    fn all_that_the_flat_map_shows_stands_in_the_same_cell() {
        let (art, mut built) = (Catalog::rich(), 0);
        let shelf = Shelf::new(&art);
        for city in towns() {
            let land = Land::of(&city, 1.5);
            let things = standing(&city, &art, &shelf, &land);
            for &cell in city.buildings().on_lots().keys() {
                let at = (cell % land.size().0, cell / land.size().0);
                let here = things.iter().filter(|it| {
                    let is_here = land.cell_at(it.at.truncate()) == Some(at);
                    is_here && !shelf.is_plant(it.model)
                });
                assert_eq!(here.count(), 1, "{at:?}");
                built += 1;
            }
            for thing in things {
                assert_eq!(thing.at.z, land.height(thing.at.truncate()));
            }
        }
        assert!(built > 100, "{built}");
    }

    #[test]
    fn houses_look_at_their_streets() {
        let art = Catalog::rich();
        let shelf = Shelf::new(&art);
        for city in towns() {
            let land = Land::of(&city, 1.5);
            for thing in standing(&city, &art, &shelf, &land) {
                let (x, y) = land.cell_at(thing.at.truncate()).expect("it is on the map");
                let cell = y * land.size().0 + x;
                if !city.buildings().on_lots().contains_key(&cell)
                    || city.roads().cells()[cell].is_some()
                    || shelf.name(thing.model).starts_with("construction")
                {
                    continue;
                }
                let is_road = |dx: f64, dy: f64| {
                    let beside = land.cell_at(on_ground(x as f64 + dx, y as f64 + dy));
                    beside
                        .is_some_and(|(x, y)| city.roads().cells()[y * land.size().0 + x].is_some())
                };
                let has_road = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];
                // Models face south, and rows run south.
                let (sin, cos) = thing.turn.sin_cos();
                let front = is_road(f64::from(sin.round()), f64::from(cos.round()));
                let any = has_road.into_iter().any(|(dx, dy)| is_road(dx, dy));
                assert!(front || !any, "{x} {y} {}", thing.turn);
            }
        }
    }

    #[test]
    fn vehicles_drive_on_the_right_and_nothing_changes_the_city() {
        let (art, mut count) = (Catalog::rich(), 0);
        let shelf = Shelf::new(&art);
        for mut city in towns() {
            for _ in 0..40 {
                city.step().expect("a good tick");
            }
            let before = serde_json::to_string(&city.saved()).expect("JSON");
            let land = Land::of(&city, 1.5);
            let things = driving(&city, &art, &shelf, &land);
            assert_eq!(things, driving(&city, &art, &shelf, &land));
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
}
