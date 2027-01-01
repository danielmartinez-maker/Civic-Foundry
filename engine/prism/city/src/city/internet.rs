//! A network of the city for fast internet. Who has it and works in an office stays at home on
//! some days, and offices earn more.

use prism_domain::internet::SavedInternet;
use prism_world::js_math::clamp01;

use super::City;
use super::features::InCity;
use crate::features::Feature;
use crate::travel::TICKS_PER_ROUND;

/// What it costs to connect a resident.
pub const PRICE: f64 = 45.0;
/// What the network costs in a month for each resident who has it.
pub const UPKEEP: f64 = 0.4;
/// The share of residents whom it can reach.
pub const MOST: f64 = 0.95;
/// The share of residents who get it in a month.
pub const PACE: f64 = 0.04;
/// How much more offices earn if all residents have it.
pub const OFFICES_EARN: f64 = 0.1;
/// Who works in an office stays at home on so many of so many days.
pub const DAYS_AT_HOME: [u64; 2] = [2, 5];
/// Many small steps never add up exactly.
const CLOSE: f64 = 1e-9;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Internet {
    is_growing: bool,
    /// From 0 to `MOST`.
    share: f64,
}

impl Feature for Internet {
    type Saved = SavedInternet;
    /// Residents.
    type Reads = f64;

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedInternet { is_growing, share } = saved;
        Self { is_growing, share }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedInternet {
            is_growing: self.is_growing,
            share: self.share,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        (0.0..=MOST).contains(&self.share)
    }

    /// Cables stay in the ground, also if the city connects nobody else.
    fn pass_month(&mut self, residents: f64) -> f64 {
        let before = self.share;
        if self.is_growing {
            let share = before + PACE;
            self.share = if share > MOST - CLOSE { MOST } else { share };
        }
        residents * ((self.share - before) * PRICE + self.share * UPKEEP)
    }
}

impl Internet {
    /// Whether the city connects more residents.
    pub fn is_growing(&self) -> bool {
        self.is_growing
    }

    /// The share of residents who have it.
    pub fn share(&self) -> f64 {
        self.share
    }

    /// How much more offices earn for it.
    pub fn office_gain(&self) -> f64 {
        OFFICES_EARN * clamp01(self.share)
    }

    /// Whether somebody who works in an office stays at home at a time when people leave for
    /// work. Who has it keeps it while the network grows, and not all are at home on one day.
    pub(crate) fn works_at_home(&self, person: u64, tick: u64) -> bool {
        // Spreads numbers that follow each other, as families have them.
        let lot = person.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
        let has_it = ((lot % 1_000) as f64) < self.share * 1_000.0;
        let [at_home, week] = DAYS_AT_HOME;
        has_it && (lot / 1_000 + tick / TICKS_PER_ROUND) % week < at_home
    }
}

impl InCity for Internet {
    fn read(&self, city: &City) -> f64 {
        city.population()
    }
}

impl City {
    pub fn internet(&self) -> &Internet {
        &self.features.internet
    }

    /// Connects more residents each month from now on, or nobody else.
    pub(super) fn do_build_internet(&mut self, is_growing: bool) {
        self.features.internet.is_growing = is_growing;
    }

    /// What it costs in a month: connecting residents while it grows, and the upkeep if so
    /// many have it.
    pub fn internet_costs(&self, share: f64) -> [f64; 2] {
        let residents = self.population();
        [residents * PACE * PRICE, residents * share * UPKEEP]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::travel::{GROUPS, Leaving};
    use prism_domain::economy::FirmKind;

    fn after(months: usize, mut it: Internet) -> Internet {
        for _ in 0..months {
            it.pass_month(100.0);
        }
        it
    }

    const GROWING: Internet = Internet {
        is_growing: true,
        share: 0.0,
    };

    #[test]
    fn it_grows_to_almost_everybody_and_stays() {
        assert_eq!(after(5, Internet::default()), Internet::default());
        let half = after(12, GROWING);
        assert!((half.share() - 0.48).abs() < 1e-12);
        let mut all = after(40, GROWING);
        assert_eq!(all.share(), MOST);
        assert!((all.pass_month(100.0) - 38.0).abs() < 1e-9, "only upkeep");
        all.is_growing = false;
        assert_eq!(after(40, all).share(), MOST);
        let mut first = GROWING;
        assert!((first.pass_month(100.0) - (180.0 + 1.6)).abs() < 1e-9);
    }

    #[test]
    fn office_workers_with_internet_are_at_home_on_two_of_five_days() {
        let all = after(40, GROWING);
        let days = |it: &Internet, person| {
            let ticks = (0..5).map(|day| day * TICKS_PER_ROUND);
            ticks.filter(|&tick| it.works_at_home(person, tick)).count()
        };
        let people: Vec<_> = (0..1_000).map(|it| days(&all, it)).collect();
        assert!(people.iter().all(|&it| it == 0 || it == 2));
        let with = people.iter().filter(|&&it| it == 2).count();
        assert!((920..=980).contains(&with), "{with}");
        // About as many on each day.
        for day in 0..5 {
            let home = |&it: &u64| all.works_at_home(it, day * TICKS_PER_ROUND);
            let count = (0..1_000).filter(home).count();
            assert!((330..=430).contains(&count), "{day} {count}");
        }
        // Who has it keeps it.
        let half = after(12, GROWING);
        for person in 0..1_000 {
            assert!(days(&half, person) <= days(&all, person));
            assert_eq!(days(&Internet::default(), person), 0);
        }
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |is_growing, share| Internet::load(Some(SavedInternet { is_growing, share }), 0);
        for share in [-0.1, 0.96, f64::NAN] {
            assert_eq!(load(true, share), None);
        }
        assert_eq!(load(false, 0.0), None);
        let it = load(false, 0.4).unwrap();
        assert_eq!(Internet::load(it.saved(), 0), Some(it));
        assert_eq!(Internet::default().saved(), None);
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn fewer_office_workers_travel_and_offices_earn_more() {
        let mut usual = City::living().ok().unwrap();
        let has_shop = |city: &City| {
            let mut firms = city.economy.firms();
            firms.any(|it| it.kind == FirmKind::RetailLocal && it.filled_jobs > 3)
        };
        while !has_shop(&usual) {
            usual.step().unwrap();
            assert!(usual.tick < 2_000, "no shop has workers");
        }
        usual.economy.turn_shops_into_offices();
        let mut city = usual.clone();
        city.features.internet.share = MOST;
        let commuters = |city: &City| -> f64 {
            let homes = (0..GROUPS).flat_map(|group| city.leaving_homes(Leaving::Homes(group)));
            homes.flat_map(|it| it.work).map(|it| it.1).sum()
        };
        assert!(commuters(&city) < commuters(&usual));
        let input = [&usual, &city].map(|it| it.economy_input().office_gain);
        assert_eq!(input, [0.0, OFFICES_EARN * MOST]);
        let revenue = |city: &City| {
            let firms = city.economy.firms();
            firms.map(|it| it.clone().book().revenue).sum::<f64>()
        };
        pass(&mut usual, 60);
        pass(&mut city, 60);
        assert!(revenue(&city) > revenue(&usual));
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"internet\""));
        city.build_internet(true);
        pass(&mut city, 130);
        assert!(city.internet().share() > 0.0);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.internet(), city.internet());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["internet"]["share"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("internet")));
    }
}
