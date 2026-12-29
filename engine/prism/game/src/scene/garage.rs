//! Remembers what never changes about vehicles, so that a tick only has to say where they are.

use std::collections::HashMap;
use std::rc::Rc;

use prism_city::city::on_street::{Fleet, OnStreet};
use prism_domain::cadastre::id_order::compare_ids;

use super::art::{Model, Picture};
use super::look::Look;

/// How a vehicle looks for as long as it is on the streets.
#[derive(Clone, Debug)]
pub(super) struct Dress {
    /// The name of its sprite.
    pub key: Rc<str>,
    pub model: Model,
    pub style: usize,
    /// Its picture as it faces east, and its paint, in this game only.
    pub rich: Option<(Picture, Look)>,
    pub takes_outer_lane: bool,
}

#[derive(Clone, Debug)]
struct Known {
    name: Rc<str>,
    /// What the looks follow from, next to the name.
    fleet: Fleet,
    dress: Dress,
    /// The last round in which it was on the streets.
    round: u64,
    /// Its position in the order of the names of all.
    rank: usize,
    /// Its position among those that were on the streets then.
    position: usize,
}

impl Known {
    fn is(&self, vehicle: &OnStreet) -> bool {
        *self.name == *vehicle.name && kind(&self.fleet) == kind(&vehicle.fleet)
    }
}

/// Everyone on the streets. Each vehicle keeps its place here until it is gone.
#[derive(Clone, Debug, Default)]
pub struct Garage {
    places: Vec<Option<Known>>,
    free: Vec<usize>,
    /// One for each kind of fleet, because names are only unique within it.
    by_name: [HashMap<Rc<str>, usize>; 4],
    /// All places with a vehicle, in the order of the names of their sprites.
    ranked: Vec<usize>,
    /// The places of those in the last round, in their order there. The next round mostly has
    /// the same, so that few names have to be searched for.
    parked: Vec<usize>,
    round: u64,
    dressed: usize,
    /// How often a name was searched for.
    searched: usize,
}

fn kind(fleet: &Fleet) -> usize {
    match fleet {
        Fleet::Private => 0,
        Fleet::Service(..) => 1,
        Fleet::Transit { .. } => 2,
        Fleet::Freight { .. } => 3,
    }
}

impl Garage {
    /// How many places there are, also those that are empty now.
    pub(super) fn len(&self) -> usize {
        self.places.len()
    }

    /// How often it was worked out how a vehicle looks.
    pub(super) fn dressed(&self) -> usize {
        self.dressed
    }

    /// Finds the place of each vehicle, and forgets those that are gone. A place gets a new
    /// owner only a round after it was left, so nobody is mistaken for who was there before.
    pub(super) fn park(
        &mut self,
        vehicles: &[OnStreet],
        dress: impl Fn(&OnStreet) -> Dress,
    ) -> Vec<usize> {
        self.round += 1;
        let mut new = Vec::new();
        let before = std::mem::take(&mut self.parked);
        let mut next = 0;
        let mut places = Vec::with_capacity(vehicles.len());
        for (position, vehicle) in vehicles.iter().enumerate() {
            let expected = before.get(next).copied();
            let expected =
                expected.filter(|&it| self.places[it].as_ref().is_some_and(|it| it.is(vehicle)));
            let place = expected.or_else(|| self.search(vehicle));
            let place = if let Some(place) = place {
                next = self.greet(place, vehicle, position, &dress) + 1;
                place
            } else {
                let place = self.add(vehicle, position, &dress);
                new.push(place);
                place
            };
            places.push(place);
        }
        let mut has_gone = false;
        for (place, known) in self.places.iter_mut().enumerate() {
            if let Some(gone) = known.take_if(|it| it.round != self.round) {
                self.by_name[kind(&gone.fleet)].remove(&gone.name);
                self.free.push(place);
                has_gone = true;
            }
        }
        if has_gone {
            let places = &self.places;
            self.ranked.retain(|&it| places[it].is_some());
        }
        let has_new = !new.is_empty();
        self.enlist(new);
        if has_gone || has_new {
            for (rank, &place) in self.ranked.iter().enumerate() {
                if let Some(known) = &mut self.places[place] {
                    known.rank = rank;
                }
            }
        }
        self.parked.clone_from(&places);
        places
    }

    fn enlist(&mut self, new: Vec<usize>) {
        let mut ranked = std::mem::take(&mut self.ranked);
        let order = |&a: &usize, &b: &usize| compare_ids(self.key(a), self.key(b));
        if new.len() > ranked.len() / 8 {
            ranked.extend(new);
            ranked.sort_by(order);
        } else {
            // Compares far fewer names than to look at all of them.
            for place in new {
                let rank = ranked.partition_point(|it| order(it, &place).is_lt());
                ranked.insert(rank, place);
            }
        }
        self.ranked = ranked;
    }

    fn search(&mut self, vehicle: &OnStreet) -> Option<usize> {
        self.searched += 1;
        self.by_name[kind(&vehicle.fleet)]
            .get(&*vehicle.name)
            .copied()
    }

    /// Returns where a known vehicle was among those in the last round.
    fn greet(
        &mut self,
        place: usize,
        vehicle: &OnStreet,
        position: usize,
        dress: impl Fn(&OnStreet) -> Dress,
    ) -> usize {
        let Some(known) = &mut self.places[place] else {
            return 0;
        };
        known.round = self.round;
        // A bus can change its line.
        if known.fleet != vehicle.fleet {
            self.dressed += 1;
            known.fleet = vehicle.fleet.clone();
            known.dress = dress(vehicle);
        }
        std::mem::replace(&mut known.position, position)
    }

    fn add(
        &mut self,
        vehicle: &OnStreet,
        position: usize,
        dress: impl Fn(&OnStreet) -> Dress,
    ) -> usize {
        self.dressed += 1;
        let name: Rc<str> = (&*vehicle.name).into();
        let known = Some(Known {
            name: name.clone(),
            fleet: vehicle.fleet.clone(),
            dress: dress(vehicle),
            round: self.round,
            rank: 0,
            position,
        });
        let place = if let Some(place) = self.free.pop() {
            self.places[place] = known;
            place
        } else {
            self.places.push(known);
            self.places.len() - 1
        };
        self.by_name[kind(&vehicle.fleet)].insert(name, place);
        place
    }

    /// Of a vehicle that was parked in the last round.
    pub(super) fn dress(&self, place: usize) -> Option<&Dress> {
        self.places[place].as_ref().map(|it| &it.dress)
    }

    /// Where a vehicle that was parked in the last round comes by the name of its sprite.
    pub(super) fn rank(&self, place: usize) -> usize {
        self.places[place].as_ref().map_or(0, |it| it.rank)
    }

    fn key(&self, place: usize) -> &str {
        self.dress(place).map_or("", |it| &it.key)
    }
}

#[cfg(test)]
mod tests {
    use prism_city::city::City;

    use super::super::art::Catalog;
    use super::super::sprites::{Sprite, Stand};
    use super::*;

    fn towns() -> impl Iterator<Item = City> {
        let lines = include_str!("../../tests/saves/towns.jsonl").lines();
        let towns = lines.map(|line| {
            let town: serde_json::Value = serde_json::from_str(line).expect("JSON");
            let save = town["save"].to_string();
            City::load(save.as_bytes()).expect("a town")
        });
        towns.chain([City::living().ok().expect("a city")])
    }

    fn car(name: &str) -> OnStreet<'_> {
        OnStreet {
            name: name.into(),
            fleet: Fleet::Private,
            x: 0.0,
            y: 0.0,
            heading: (1.0, 0.0),
            is_queued: false,
            ahead: None,
        }
    }

    fn park(garage: &mut Garage, vehicles: &[OnStreet]) -> Vec<usize> {
        garage.park(vehicles, |it| Dress {
            key: (&*it.name).into(),
            model: Model::Sedan,
            style: 0,
            rich: None,
            takes_outer_lane: false,
        })
    }

    #[test]
    fn vehicles_look_the_same_whether_they_are_known_or_new() {
        let mut most = 0;
        for art in [Catalog::rich(), Catalog::default()] {
            for mut city in towns() {
                let mut garage = Garage::default();
                for tick in 0..40 {
                    assert!(city.step().is_ok());
                    let stand = Stand {
                        city: &city,
                        art: &art,
                        turn: tick / 5 % 4,
                    };
                    let known = stand.parked(&mut garage).into_iter();
                    let known: Vec<Sprite> = known.map(|(_, sprite)| sprite).collect();
                    assert_eq!(known, stand.vehicles());
                    most = most.max(known.len());
                }
            }
        }
        assert!(most > 20, "{most}");
    }

    #[test]
    fn looks_are_worked_out_once_for_each_vehicle() {
        let mut garage = Garage::default();
        let vehicles = [car("a"), car("b")];
        for _ in 0..100 {
            assert_eq!(park(&mut garage, &vehicles), [0, 1]);
        }
        assert_eq!(garage.dressed(), 2);
    }

    #[test]
    fn names_are_only_searched_for_who_comes_out_of_order() {
        let mut garage = Garage::default();
        let mut names = vec!["a", "b", "c", "d", "e"];
        let mut searched = |names: &[&str], places: &[usize]| {
            let before = garage.searched;
            let vehicles: Vec<_> = names.iter().map(|it| car(it)).collect();
            assert_eq!(park(&mut garage, &vehicles), places);
            garage.searched - before
        };
        assert_eq!(searched(&names, &[0, 1, 2, 3, 4]), 5);
        assert_eq!(searched(&names, &[0, 1, 2, 3, 4]), 0);
        // All after someone who is gone are found from the next one on.
        names.remove(1);
        assert_eq!(searched(&names, &[0, 2, 3, 4]), 1);
        names.insert(2, "f");
        assert_eq!(searched(&names, &[0, 2, 1, 3, 4]), 1);
        names.reverse();
        assert!(searched(&names, &[4, 3, 1, 2, 0]) > 0);
    }

    #[test]
    fn nobody_takes_a_place_in_the_round_in_which_it_is_left() {
        let mut garage = Garage::default();
        assert_eq!(park(&mut garage, &[car("a"), car("b")]), [0, 1]);
        assert_eq!(park(&mut garage, &[car("c"), car("b")]), [2, 1]);
        assert_eq!(
            park(&mut garage, &[car("d"), car("b"), car("c")]),
            [0, 1, 2]
        );
        assert_eq!(garage.len(), 3);
        // Who comes back is new.
        assert_eq!(park(&mut garage, &[car("a")]), [3]);
        assert_eq!(garage.dressed(), 5);
    }

    #[test]
    fn a_bus_on_another_line_gets_other_looks() {
        let mut garage = Garage::default();
        for (line, dressed) in [("1", 1), ("1", 1), ("2", 2)] {
            let bus = OnStreet {
                fleet: Fleet::Transit {
                    mode: prism_domain::transit::TransitMode::Bus,
                    line: line.into(),
                },
                ..car("bus")
            };
            // A car of the same name is someone else.
            assert_eq!(park(&mut garage, &[bus, car("bus")]), [0, 1]);
            assert_eq!(garage.dressed(), dressed + 1);
        }
    }
}
