//! The cemeteries of a city, and those who died there.

use std::collections::BTreeMap;

use super::{City, PlaceRefusal};
use crate::funerals::{Funerals, Kind, LONGEST_WAY};
use crate::routes::Board;

impl City {
    pub fn funerals(&self) -> &Funerals {
        &self.funerals
    }

    /// Builds a cemetery or crematorium at these coordinates and pays for it.
    pub(super) fn do_place_cemetery(
        &mut self,
        kind: Kind,
        x: f64,
        y: f64,
    ) -> Result<(), PlaceRefusal> {
        let cell = self.free_cell(x, y)?;
        let definition = kind.definition();
        self.treasury
            .try_debit(
                definition.construction_cost,
                format!("Build {}", definition.label),
            )
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.funerals.open(cell, kind);
        Ok(())
    }

    /// Sends hearses to those who died this month and those who still wait.
    pub(super) fn hold_funerals(&mut self, died: &BTreeMap<Option<usize>, u32>) {
        self.funerals.mourn(self.tick, died);
        let homes = self.funerals.waiting_by_cell();
        let paid = self.services.payment_ratio();
        let ways: BTreeMap<usize, BTreeMap<usize, f64>> = {
            let streets = self.streets();
            let doors = homes.keys().map(|&home| (home, streets.doors(home)));
            let doors: Vec<_> = doors.collect();
            let ends = doors.iter().flat_map(|it| it.1.iter().copied());
            let ends = streets.network.ends(ends);
            // Nobody has to look for a way if nobody waits.
            let places = self.funerals.list().filter(|_| !homes.is_empty());
            let mut board = Board::default();
            let ways = places.map(|(place, _)| {
                let cost = |way: usize| streets.costs[way];
                let starts = streets.doors(place);
                let network = streets.network;
                let costs = network.costs_from(&mut board, &starts, &ends, LONGEST_WAY, cost);
                let ways = doors.iter().filter_map(|(home, doors)| {
                    let ways = doors.iter().filter_map(|&door| costs[door]);
                    Some((*home, ways.min_by(f64::total_cmp)?))
                });
                (place, ways.collect())
            });
            ways.collect()
        };
        let way = |place: usize, home: usize| ways.get(&place)?.get(&home).copied();
        self.funerals.hold(paid, way);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{CityError, Cleared};

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// Where something fits in the living city.
    fn free_site(city: &City) -> (f64, f64) {
        let width = city.world.terrain().grid.width;
        let mut trial = city.clone();
        (0..city.world.terrain().buildable.len())
            .map(|cell| ((cell % width) as f64, (cell / width) as f64))
            .find(|&(x, y)| trial.place_cemetery(Kind::Crematorium, x, y).is_ok())
            .unwrap()
    }

    /// The home with the most people.
    fn home(city: &City) -> usize {
        let homes = city.residents_by_cell().into_iter();
        homes.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0
    }

    #[test]
    fn deaths_create_deathcare_demand_and_unmet_demand_harms_health() {
        let mut city = City::living().ok().unwrap();
        while city.population() < 150.0 {
            city.step().unwrap();
        }
        city.run_life_cycle(city.tick + 50, 1.0);
        let home = home(&city);
        let mut with = city.clone();
        let (x, y) = free_site(&city);
        with.place_cemetery(Kind::Crematorium, x, y).unwrap();
        let (mut waited, mut ill) = (0, 0.0);
        for month in 1..=6 {
            for city in [&mut city, &mut with] {
                // An epidemic.
                city.hold_funerals(&BTreeMap::from([(Some(home), 12)]));
                city.run_life_cycle(city.tick + 50, 1.0);
            }
            assert_eq!(with.funerals().waiting(), 0, "{month}");
            waited += city.funerals().waiting();
            let health = |city: &City| {
                let people = city.households().living_at(home);
                let people = people.flat_map(|it| it.1.members.iter());
                let all: Vec<_> = people.map(|it| f64::from(it.health)).collect();
                all.iter().sum::<f64>() / all.len() as f64
            };
            ill += health(&with) - health(&city);
        }
        assert!(waited > 100, "{waited}");
        assert!(ill > 6.0, "{ill}");
        let died = with.households().summary().life_cycle.deaths;
        assert!(died >= 0.0);
    }

    #[test]
    fn cemeteries_can_be_built_saved_and_cleared() {
        let mut city = City::living().ok().unwrap();
        let (x, y) = free_site(&city);
        let staff = city.funerals().staff();
        let money = city.treasury.balance();
        city.place_cemetery(Kind::Cemetery, x, y).unwrap();
        let cost = Kind::Cemetery.definition().construction_cost;
        assert_eq!(city.treasury.balance(), money - cost);
        assert!(city.funerals().staff() > staff);
        assert!(city.place_cemetery(Kind::Cemetery, x, y).is_err());
        let home = home(&city);
        city.hold_funerals(&BTreeMap::from([(Some(home), 40), (None, 2)]));
        assert!(city.funerals().waiting() > 0);

        // The new staff begins with the next tick.
        city.step().unwrap();
        let bytes = save(&city);
        let mut again = City::load(&bytes).ok().unwrap();
        assert_eq!(again.funerals(), city.funerals());
        for _ in 0..120 {
            city.step().unwrap();
            again.step().unwrap();
        }
        assert_eq!(save(&again), save(&city));

        let (cell, place) = city.funerals().list().next().unwrap();
        assert!(place.graves > 0);
        assert_eq!(city.tear_down(cell).ok(), Some(Cleared::Cemetery));
        assert_eq!(city.funerals().list().count(), 0);
    }

    #[test]
    fn impossible_funerals_are_refused() {
        let mut city = City::living().ok().unwrap();
        let (x, y) = free_site(&city);
        city.place_cemetery(Kind::Cemetery, x, y).unwrap();
        let home = home(&city);
        city.hold_funerals(&BTreeMap::from([(Some(home), 40)]));
        let good: serde_json::Value = serde_json::from_slice(&save(&city)).unwrap();
        let is_refused = |path: &str, value: serde_json::Value| {
            let mut save = good.clone();
            *save.pointer_mut(path).unwrap() = value;
            let loaded = City::load(&serde_json::to_vec(&save).unwrap());
            matches!(loaded, Err(CityError::Damaged("funerals")))
        };
        assert!(is_refused("/funerals/places/0/graves", 601.into()));
        assert!(is_refused("/funerals/places/0/x", 0.5.into()));
        assert!(is_refused("/funerals/places/0/lastMonth", 599.into()));
        assert!(is_refused("/funerals/waiting/0/count", 0.into()));
        assert!(is_refused("/funerals/waiting/0/since", 1_000_000.into()));
        assert!(is_refused("/funerals/waiting/0/x", (-1).into()));
        assert!(is_refused("/funerals/elsewhere", 2_000_000.into()));
        let twice = good["funerals"]["places"][0].clone();
        assert!(is_refused(
            "/funerals/places",
            vec![twice.clone(), twice].into()
        ));
    }
}
