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
        let (moves, changes) = self.households.change_incomes(&chances, owned);
        self.residents.change_bands(&changes);
        self.households.follow(&self.residents);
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
            let housed = city.residents.housed().iter();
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
        assert!(after.this_year.risen > 0.0 && after.this_year.fallen > 0.0);
    }

    #[test]
    fn nobody_gets_lost_and_everyone_keeps_the_home_and_the_money() {
        let mut city = town();
        let wealth = |city: &City| {
            let groups = city.households().savings();
            groups.fold([0.0, 0.0], |[count, cents], (_, _, households, each)| {
                [count + households, cents + households * each]
            })
        };
        let places = |city: &City| city.households().people_by_cell();
        let (people_before, money, cells) = (people(&city), wealth(&city), places(&city));
        for month in 0..12 {
            city.change_incomes(city.tick + 50 * month, 50);
        }
        let people_after = people(&city);
        let sum = |it: [f64; 3]| it.iter().fold(0.0, |sum, it| sum + it);
        assert!((sum(people_before) - sum(people_after)).abs() < 1e-6);
        assert!((people_before[0] - people_after[0]).abs() > 1e-3);
        for (cell, count) in places(&city) {
            assert!((cells[&cell] - count).abs() < 1e-6);
        }
        let now = wealth(&city);
        assert!((money[0] - now[0]).abs() < 1e-6);
        // Groups share their money in whole cents.
        assert!(
            (money[1] - now[1]).abs() < 50.0 * money[0],
            "{money:?} {now:?}"
        );
    }

    #[test]
    fn households_that_fall_can_be_saved_with_what_they_kept() {
        let mut city = town();
        let rich = |city: &City| {
            let groups = city.households().savings();
            groups
                .filter(|(home, ..)| home.band == Band::Lower)
                .fold(0.0, |most: f64, it| most.max(it.3))
        };
        let before = rich(&city);
        for month in 0..24 {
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
