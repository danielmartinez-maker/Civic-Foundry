//! What the mayor promised, and whether residents see that it is kept.

use super::City;
use crate::elections::{FEWEST_ADULTS, is_season};
use crate::opinion::Concern;
use crate::promises::{Promise, PromiseRefusal, can_rise, due, goal, swing};

impl City {
    pub fn promise(&self) -> Option<&Promise> {
        self.promise.as_ref()
    }

    /// What the mayor would promise about something now, or why that cannot be.
    pub fn possible_promise(&self, topic: Concern) -> Result<Promise, PromiseRefusal> {
        if self.elections().open_seat_due() {
            return Err(PromiseRefusal::TermLimited);
        }
        if self.promise.is_some() {
            return Err(PromiseRefusal::Underway);
        }
        if !is_season(self.tick) {
            return Err(PromiseRefusal::TooEarly);
        }
        let opinion = self.public_opinion().city;
        let voters = opinion.filter(|it| it.adults >= FEWEST_ADULTS);
        let judged = voters.ok_or(PromiseRefusal::NoVote)?.of(topic);
        if judged.importance <= 0.0 {
            return Err(PromiseRefusal::NotKnown);
        }
        if !can_rise(judged.satisfaction) {
            return Err(PromiseRefusal::GoodAlready);
        }
        Ok(Promise {
            tick: self.tick,
            topic,
            satisfaction: judged.satisfaction,
            is_kept: false,
        })
    }

    /// Promises that something becomes better, or changes nothing.
    pub(super) fn do_give_promise(&mut self, topic: Concern) -> Result<Promise, PromiseRefusal> {
        let promise = self.possible_promise(topic)?;
        self.promise = Some(promise);
        Ok(promise)
    }

    /// The share of voters whom the promise wins now, or loses if it is below 0.
    pub fn promise_swing(&self) -> f64 {
        let promise = self.promise.as_ref();
        promise.map_or(0.0, |it| swing(it, self.tick))
    }

    /// Sees at the end of a month whether residents are satisfied enough.
    pub(super) fn review_promise(&mut self) {
        let Some(mut promise) = self.promise else {
            return;
        };
        let opinion = self.public_opinion().city;
        promise.is_kept =
            opinion.is_some_and(|it| it.of(promise.topic).satisfaction >= goal(&promise));
        self.promise = Some(promise);
    }

    /// Forgets the promise after the election by which it had to be kept.
    pub(super) fn end_promise(&mut self, tick: u64) {
        self.promise = self.promise.filter(|it| tick < due(it));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::promises::{BROKEN, HOPE, KEPT};

    fn pass(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn support(city: &City) -> f64 {
        let city = city.public_opinion().city.unwrap();
        city.votes_for / (city.votes_for + city.votes_against)
    }

    /// Something that can become better, a year and a half after the city began.
    fn town() -> (City, Concern) {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 900);
        let mut topics = crate::opinion::CONCERNS.into_iter();
        let topic = topics.find(|&it| city.possible_promise(it).is_ok());
        (city, topic.unwrap())
    }

    #[test]
    fn a_promise_wins_votes_until_it_is_broken() {
        let mut early = City::living().ok().unwrap();
        let refused = early.give_promise(Concern::Work);
        assert_eq!(refused, Err(PromiseRefusal::TooEarly));
        let (mut city, topic) = town();
        let before = support(&city);
        let promise = city.give_promise(topic).unwrap();
        assert_eq!(city.promise_swing(), HOPE);
        assert!(support(&city) > before);
        assert_eq!(city.give_promise(topic), Err(PromiseRefusal::Underway));
        city.tick = 2_350;
        let set = |city: &mut City, satisfaction, is_kept| {
            city.promise = Some(Promise {
                satisfaction,
                is_kept,
                ..promise
            });
        };
        set(&mut city, 0.9, true);
        assert_eq!(city.promise_swing(), KEPT);
        let kept = support(&city);
        let now = city.public_opinion().city.unwrap().of(topic).satisfaction;
        assert!(now < 1.0);
        city.review_promise();
        assert_eq!(city.promise_swing(), -BROKEN);
        assert!(support(&city) < kept);
        set(&mut city, f64::max(now - 0.2, 0.0), false);
        if now >= 0.1 {
            city.review_promise();
            assert_eq!(city.promise_swing(), KEPT);
        }
        city.end_promise(2_350);
        assert!(city.promise().is_some());
        city.end_promise(2_400);
        assert_eq!(city.promise(), None);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let (mut city, topic) = town();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"promise\""));
        city.give_promise(topic).unwrap();
        pass(&mut city, 1_190);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.promise(), city.promise());
        pass(&mut city, 1_260);
        pass(&mut loaded, 1_260);
        assert!(city.promise().is_some());
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["promise"]["satisfaction"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("promise")));
    }
}
