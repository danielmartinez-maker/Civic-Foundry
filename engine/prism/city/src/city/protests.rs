//! Marches in the streets of a city.

use super::City;
use crate::opinion::Opinion;
use crate::petitions::Ending;
use crate::protests::{MARCH_TICKS, March, Outcome, ProtestRefusal, Protests};
use crate::services::ServiceKind;

const TICKS_PER_MONTH: u64 = 50;

impl City {
    pub fn protests(&self) -> &Protests {
        &self.protests
    }

    /// The two ends of the street that a march closes. `None` if nobody marches or the
    /// district has no street.
    pub fn march_street(&self) -> Option<[usize; 2]> {
        self.obstructions.march(&self.network, self.tick)
    }

    /// Whether there is anyone who could clear a street.
    pub fn has_police(&self) -> bool {
        let services = self.services.list().iter();
        let mut kinds = services.map(|it| it.definition.kind);
        kinds.any(|it| it == ServiceKind::PoliceStation)
    }

    /// Talks with those who march. They go home and expect that things get better.
    pub(super) fn do_talk_with_protesters(&mut self) -> Result<March, ProtestRefusal> {
        let march = self.protests.talk(self.tick)?;
        self.reopen_march_street();
        Ok(march)
    }

    /// Has the police clear the street.
    pub(super) fn do_clear_protest(&mut self) -> Result<March, ProtestRefusal> {
        if self.protests.march().is_some() && !self.has_police() {
            return Err(ProtestRefusal::NoPolice);
        }
        let march = self.protests.clear(self.tick)?;
        self.reopen_march_street();
        Ok(march)
    }

    /// What everyone would think, and vote today, if the march ended like this. `None`
    /// without a march or without adults.
    pub fn votes_after_march(&self, outcome: Outcome) -> Option<Opinion> {
        self.protests.march()?;
        let protests = self.protests.after(outcome, self.tick);
        let swings = self.swings(&self.petitions, &protests);
        self.opinion_with(self.topics(), &swings).city
    }

    /// Whether a march began in the month that ends at a tick.
    pub(super) fn has_new_march(&self, tick: u64) -> bool {
        let march = self.protests.march();
        march.is_some_and(|it| it.until + TICKS_PER_MONTH == tick + MARCH_TICKS)
    }

    /// Residents who are angry for long go onto the streets, and others go home.
    pub(super) fn review_protests(&mut self, tick: u64) {
        let opinion = self.public_opinion();
        let last = self.petitions.remembered().last();
        let broken = last.filter(|it| it.tick == tick && it.ending == Ending::Broken);
        let betrayed = broken.map(|it| it.district);
        let march = self
            .protests
            .review(tick, &opinion.districts, betrayed, self.temper());
        if self.protests.march().is_none() {
            self.reopen_march_street();
        }
        let Some(march) = march else {
            return;
        };
        if let Some(way) = self.busiest_street(march.district) {
            self.obstructions
                .march_on(&self.network, way, tick, march.until);
            self.reprice_streets();
        }
    }

    fn reopen_march_street(&mut self) {
        if self.obstructions.end_march() {
            self.reprice_streets();
        }
    }

    /// The street of a district with the most cars and trucks that nothing closes yet.
    fn busiest_street(&self, district: usize) -> Option<usize> {
        let network = &self.network;
        let places = &self.field_services.districts;
        let mut vehicles = vec![0.0; network.carriageways().len()];
        for (way, count) in self.traffic.on_the_road(network) {
            // Both directions of a street have the same name.
            vehicles[way.min(network.opposite(way))] += count;
        }
        let effects = self.obstructions.effects(network, self.tick);
        let is_here = |way: usize| {
            let ends = network.ends_of(way);
            ends.iter().all(|&it| places.by_cell[it] == Some(district))
        };
        let ways = network.ways_by_ends().iter().copied();
        let ways = ways
            .filter(|&way| way <= network.opposite(way) && is_here(way))
            .filter(|&way| !effects[way].is_closed());
        ways.reduce(|most, way| {
            if vehicles[way] > vehicles[most] {
                way
            } else {
                most
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use prism_domain::compat::city_save::ByZone;

    fn run(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    /// The town with little that anyone did for it and high taxes, when people begin to march.
    fn marching() -> City {
        let mut city = City::living().ok().unwrap();
        let rates = ByZone {
            residential: 0.25,
            commercial: 0.25,
            industrial: 0.25,
        };
        city.set_taxes(rates).unwrap();
        while city.protests().march().is_none() {
            assert!(city.tick < 2_400, "nobody marches");
            city.step().unwrap();
        }
        city
    }

    fn give_police(city: &mut City) {
        let width = city.world.terrain().grid.width;
        let cells = 0..city.world.terrain().grid.len();
        let mut places = cells.map(|cell| ((cell % width) as f64, (cell / width) as f64));
        let police = ServiceKind::PoliceStation;
        assert!(places.any(|(x, y)| city.place_service(police, x, y).is_ok()));
    }

    fn is_closed(city: &City, street: [usize; 2]) -> bool {
        let effects = city.obstructions.effects(&city.network, city.tick);
        let mut ways = 0..effects.len();
        let way = ways.find(|&it| city.network.ends_of(it) == street);
        effects[way.unwrap()].is_closed()
    }

    fn saved(city: &City) -> serde_json::Value {
        serde_json::to_value(city.saved()).unwrap()
    }

    #[test]
    fn a_neglected_district_closes_its_busiest_street() {
        let mut city = marching();
        let march = city.protests().march().unwrap();
        let street = city.march_street().unwrap();
        let district = &city.field_services.districts.by_cell;
        assert!(
            street
                .iter()
                .all(|&it| district[it] == Some(march.district))
        );
        assert!(is_closed(&city, street));
        let began = city.tick;
        assert!(city.has_new_march(began + 50) && !city.has_new_march(began + 100));
        run(&mut city, march.until - 1);
        assert_eq!(city.march_street(), Some(street));
        // Compared in the same tick, as other people live here later.
        let votes = city.public_opinion().city.unwrap().votes_for;
        let waited = city.votes_after_march(Outcome::Waited).unwrap();
        assert!(waited.votes_for < votes);
        run(&mut city, march.until);
        assert_eq!((city.protests().march(), city.march_street()), (None, None));
        assert!(!is_closed(&city, street));
        assert_eq!(city.protests().remembered()[0].outcome, Outcome::Waited);
    }

    #[test]
    fn the_mayor_can_talk_or_send_the_police() {
        let city = marching();
        let votes = |city: &City| city.public_opinion().city.unwrap().votes_for;
        let after = |outcome| city.votes_after_march(outcome).unwrap().votes_for;
        assert!(after(Outcome::Kept) > votes(&city));
        assert!(after(Outcome::Cleared) < after(Outcome::Waited));

        let mut talks = city.clone();
        let march = talks.talk_with_protesters().unwrap();
        assert!(talks.protests().talks().contains_key(&march.district));
        assert_eq!(votes(&talks), votes(&city), "nothing got better yet");
        let street = city.march_street().unwrap();
        let mut cleared = city.clone();
        give_police(&mut cleared);
        cleared.clear_protest().unwrap();
        assert_eq!(votes(&cleared), after(Outcome::Cleared));
        for city in [&mut talks, &mut cleared] {
            assert_eq!(city.march_street(), None);
            assert!(!is_closed(city, street));
            assert_eq!(city.clear_protest(), Err(ProtestRefusal::NoMarch));
            assert_eq!(city.talk_with_protesters(), Err(ProtestRefusal::NoMarch));
        }
    }

    #[test]
    fn without_a_police_station_nobody_clears_streets() {
        let mut city = marching();
        let march = city.protests().march();
        assert_eq!(city.clear_protest(), Err(ProtestRefusal::NoPolice));
        assert_eq!(city.protests().march(), march);
        assert!(city.march_street().is_some());
        city.talk_with_protesters().unwrap();
        assert_eq!(city.clear_protest(), Err(ProtestRefusal::NoMarch));
    }

    #[test]
    fn protests_go_on_after_loading() {
        let mut early = City::living().ok().unwrap();
        run(&mut early, 200);
        assert!(saved(&early).get("protests").is_none(), "nobody is angry");
        let mut city = marching();
        let began = city.tick;
        run(&mut city, began + 20);
        let save = saved(&city);
        let mut again = City::load(save.to_string().as_bytes()).ok().unwrap();
        assert_eq!(again.march_street(), city.march_street());
        for city in [&mut city, &mut again] {
            city.talk_with_protesters().unwrap();
            run(city, began + 100);
        }
        assert_eq!(saved(&again), saved(&city));

        let mut other = save.clone();
        other["protests"]["march"]["district"] = 99.into();
        let refused = City::load(other.to_string().as_bytes()).err();
        assert_eq!(refused, Some(CityError::Damaged("protests")));
    }
}
