//! Lets households move to other income groups, where they live.

use prism_domain::mobility::SavedMoves;

use super::City;
use crate::homes::Home;
use crate::mobility::{Chances, Mobility};

impl City {
    /// What the city offers those who want to rise.
    pub fn chances(&self) -> Chances {
        Chances {
            work: self.employment_rate(),
            schools: self.graduates(),
            college: self.economy.graduate_share(),
            reach: self.person_accessibility(),
        }
    }

    pub fn mobility(&self) -> &Mobility {
        &self.mobility
    }

    /// How many households would move in a year with these chances.
    pub fn moves_with(&self, chances: &Chances) -> SavedMoves {
        let owned = |home: Home| self.public_homes.is_at(home.address.cell);
        let movers = self.households.movers(chances, owned);
        movers.fold(SavedMoves::default(), |sum, it| SavedMoves {
            risen: sum.risen + it.rising,
            fallen: sum.fallen + it.falling,
        })
    }

    /// Lets some households rise or fall in the month up to a tick. They keep their homes
    /// and what they own and owe. Homes of the city are only for low incomes, so nobody
    /// there rises.
    pub(super) fn change_incomes(&mut self, tick: u64, month: u64) {
        let chances = self.chances();
        let homes = &self.public_homes;
        let owned = |home: Home| homes.is_at(home.address.cell);
        let moves = self.households.change_incomes(tick, &chances, owned);
        self.mobility.note(tick, month, moves);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes::{BANDS, Band};

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn town() -> City {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 600);
        city
    }

    fn people(city: &City) -> [f64; 3] {
        BANDS.map(|band| {
            let housed = city.households.housed().iter();
            let theirs = housed.filter(|(home, _)| home.band == band);
            theirs.fold(0.0, |sum, (_, count)| sum + count)
        })
    }

    #[test]
    fn some_households_rise_and_fall_each_month() {
        let mut city = town();
        let before = city.mobility().this_year;
        pass(&mut city, 50);
        let after = city.mobility();
        assert_eq!(
            after.last_year.map(|it| it.risen >= before.risen),
            Some(true)
        );
        // Only a few of a hundred households rise or fall in a year.
        let mut sum = after.this_year;
        for _ in 0..8 {
            pass(&mut city, 600);
            let year = city.mobility().last_year.unwrap();
            sum.risen += year.risen;
            sum.fallen += year.fallen;
        }
        assert!(sum.risen > 0.0 && sum.fallen > 0.0, "{sum:?}");
    }

    #[test]
    fn nobody_gets_lost_and_everyone_keeps_the_home_and_the_money() {
        let mut city = town();
        let wealth = |city: &City| {
            (city.households().all().len(), city.households().wealth())
        };
        let places = |city: &City| city.households().people_by_cell();
        let bands = |city: &City| {
            let all = city.households().all().iter();
            all.map(|it| it.band).collect::<Vec<_>>()
        };
        let bands_before = bands(&city);
        let (people_before, money, cells) = (people(&city), wealth(&city), places(&city));
        for month in 0..60 {
            city.change_incomes(city.tick + 50 * month, 50);
        }
        let people_after = people(&city);
        let sum = |it: [f64; 3]| it.iter().fold(0.0, |sum, it| sum + it);
        assert!((sum(people_before) - sum(people_after)).abs() < 1e-6);
        assert_ne!(bands(&city), bands_before);
        for (cell, count) in places(&city) {
            assert!((cells[&cell] - count).abs() < 1e-6);
        }
        let now = wealth(&city);
        assert_eq!(money, now);
    }

    #[test]
    fn households_that_fall_can_be_saved_with_what_they_kept() {
        let mut city = town();
        let rich = |city: &City| {
            let homes = city.households().at_home();
            let poor = homes.filter(|(home, _)| home.band == Band::Lower);
            poor.fold(0, |sum, (_, it)| sum + it.savings)
        };
        let before = rich(&city);
        for month in 0..60 {
            city.change_incomes(city.tick + 50 * month, 50);
        }
        assert!(rich(&city) > before);
        let save = serde_json::to_vec(&city.saved()).unwrap();
        assert!(City::load(&save).is_ok());
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = town();
        pass(&mut city, 70);
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let mut other = City::load(&save).ok().unwrap();
        assert_eq!(other.mobility(), city.mobility());
        pass(&mut city, 200);
        pass(&mut other, 200);
        let saves = [city, other].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert_eq!(saves[0], saves[1]);
        let mut save: serde_json::Value = serde_json::from_slice(&save).unwrap();
        save["mobility"]["thisYear"]["risen"] = (-1.0).into();
        assert!(City::load(save.to_string().as_bytes()).is_err());
    }

    #[test]
    fn better_chances_let_more_rise() {
        let city = town();
        let now = city.chances();
        let schools = Chances {
            schools: 0.0,
            ..now
        };
        assert!(city.moves_with(&schools).risen < city.moves_with(&now).risen);
        let jobless = Chances { work: 0.0, ..now };
        let moves = city.moves_with(&jobless);
        assert_eq!(moves.risen, 0.0);
        assert!(moves.fallen > city.moves_with(&now).fallen);
    }
}
