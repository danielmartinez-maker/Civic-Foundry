//! Everyone in the city by name, as players see them.

use super::City;
use crate::people::{Age, Education, Household, Job};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occupation {
    Student,
    Employed(Job),
    Unemployed,
    AtHome,
    Retired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Person {
    pub first_name: &'static str,
    pub last_name: &'static str,
    pub years: u32,
    pub age: Age,
    pub occupation: Occupation,
    pub education: Education,
    /// From 0 to 100.
    pub health: u8,
    pub preparation: Option<crate::people::SchoolPreparation>,
}

impl City {
    /// Everyone who lives in a home, with that home, in the order of the homes.
    pub fn named_people(&self) -> impl Iterator<Item = (usize, Person)> {
        let at_home = self.households.at_home();
        at_home.flat_map(|(home, it)| {
            let people = self.known(it);
            people.map(move |person| (home.address.cell, person))
        })
    }

    /// Everyone who lives in a building. Those who live together come one after another.
    pub fn people_in(&self, building: usize) -> Vec<Person> {
        let households = self.households.living_at(building);
        households.flat_map(|(_, it)| self.known(it)).collect()
    }

    /// The households in a building, with those who belong to them.
    pub fn households_in(&self, building: usize) -> Vec<(&Household, Vec<Person>)> {
        let households = self.households.living_at(building);
        let with_people = |(_, it)| (it, self.known(it).collect());
        households.map(with_people).collect()
    }

    fn known<'a>(&self, household: &'a Household) -> impl Iterator<Item = Person> + use<'a> {
        let (seed, today) = (self.households.seed, self.households.today());
        household.members.iter().map(move |it| {
            let (first_name, last_name) = it.name(seed);
            let age = it.age(today);
            Person {
                first_name,
                last_name,
                years: it.years(today) as u32,
                age,
                occupation: match (age, it.job) {
                    (Age::Child, _) => Occupation::Student,
                    (Age::Senior, _) => Occupation::Retired,
                    _ if it.studies => Occupation::Student,
                    _ if it.is_at_home(today) => Occupation::AtHome,
                    (_, Some(job)) => Occupation::Employed(job),
                    (_, None) => Occupation::Unemployed,
                },
                education: it.education,
                health: it.health,
                preparation: it.preparation,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_with_a_home_has_a_name_and_lives_somewhere() {
        let city = City::living().ok().unwrap();
        let named: Vec<_> = city.named_people().collect();
        let housed = city.population() - city.households().homeless();
        assert_eq!(named.len() as f64, housed);
        let (home, _) = named[0];
        let here: Vec<_> = named
            .iter()
            .filter(|it| it.0 == home)
            .map(|it| it.1)
            .collect();
        assert_eq!(city.people_in(home), here);
        assert_eq!(here.len() as f64, city.households().people_at(home));
        let at_work = |it: &&(usize, Person)| matches!(it.1.occupation, Occupation::Employed(_));
        assert!(named.iter().filter(at_work).count() > 0);
    }

    #[test]
    fn people_keep_their_name_and_job_when_the_city_is_loaded_again() {
        let city = City::living().ok().unwrap();
        let loaded = City::load(&city.save_file().unwrap()).unwrap();
        assert!(loaded.named_people().eq(city.named_people()));
    }
}
