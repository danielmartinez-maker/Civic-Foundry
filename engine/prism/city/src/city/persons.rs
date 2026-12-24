//! Residents as persons.
//!
//! The city only counts people. Who they are follows from the seed and their number, so
//! they are only made up when someone looks.

use std::cmp::Reverse;

use super::City;
use crate::homes::{Address, Band, Tenure};
use crate::households::{HouseholdKind, KINDS, STUDYING_SHARE, members, size};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Age {
    /// Up to 17 years old.
    Child,
    Youth,
    /// From 25 to 64 years old.
    Adult,
    Senior,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occupation {
    Student,
    Employed,
    Unemployed,
    Retired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Person {
    pub first_name: &'static str,
    pub last_name: &'static str,
    pub years: u32,
    pub age: Age,
    pub occupation: Occupation,
}

const FIRST_NAMES: [&str; 16] = [
    "Ana", "Mateo", "Sofia", "Daniel", "Lucia", "Tomas", "Elena", "Marco", "Isabel", "Rafael",
    "Camila", "Luis", "Maya", "Noah", "Aisha", "David",
];
const LAST_NAMES: [&str; 16] = [
    "Torres",
    "Rivera",
    "Chen",
    "Patel",
    "Johnson",
    "Garcia",
    "Kim",
    "Nguyen",
    "Martinez",
    "Williams",
    "Lopez",
    "Singh",
    "Brown",
    "Hernandez",
    "Wilson",
    "Santos",
];

// What a person's numbers are for. They must not change.
const BIRTH: u32 = 0x50e2_50e2;
const FIRST_NAME: u32 = 0x85eb_ca6b;
const LAST_NAME: u32 = FIRST_NAME ^ 0xa53a_9d3d;
const STUDIES: u32 = 0x27d4_eb2f;
const WORK: u32 = STUDIES ^ 0x9fb2_1c65;

/// A number from 0 to 1 that is always the same for a person and purpose.
fn draw(seed: u32, person: u64, purpose: u32) -> f64 {
    let mut mixed = seed ^ (person as u32).wrapping_mul(0x9e37_79b1) ^ purpose;
    mixed ^= mixed >> 16;
    mixed = mixed.wrapping_mul(0x7feb_352d);
    mixed ^= mixed >> 15;
    mixed = mixed.wrapping_mul(0x846c_a68b);
    mixed ^= mixed >> 16;
    let mixed = if mixed == 0 { 0x6d2b_79f5 } else { mixed };
    f64::from(mixed) / 2_f64.powi(32)
}

impl Person {
    fn new(seed: u32, number: u64, age: Age, employment: f64) -> Self {
        let pick = |purpose, count: u32| (draw(seed, number, purpose) * f64::from(count)) as u32;
        let (youngest, oldest) = match age {
            Age::Child => (0, 17),
            Age::Youth => (18, 24),
            Age::Adult => (25, 64),
            Age::Senior => (65, 94),
        };
        let occupation = match age {
            Age::Child => Occupation::Student,
            Age::Senior => Occupation::Retired,
            Age::Youth if draw(seed, number, STUDIES) < STUDYING_SHARE => Occupation::Student,
            _ if draw(seed, number, WORK) < employment => Occupation::Employed,
            _ => Occupation::Unemployed,
        };
        Self {
            first_name: FIRST_NAMES[pick(FIRST_NAME, 16) as usize],
            last_name: LAST_NAMES[pick(LAST_NAME, 16) as usize],
            years: youngest + pick(BIRTH, oldest - youngest + 1),
            age,
            occupation,
        }
    }
}

/// Makes whole numbers of these that add up to `total`. Those that lose most when rounded
/// down get the rest, the first of equal ones first.
fn whole_shares(shares: &[f64], total: u64) -> Vec<u64> {
    const QUANTUM: f64 = 1e6;
    let parts = shares.iter().map(|share| (share * QUANTUM).round() as u64);
    let parts: Vec<_> = parts.collect();
    let mut whole: Vec<_> = parts.iter().map(|part| part / QUANTUM as u64).collect();
    let mut sum: u64 = whole.iter().sum();
    debug_assert!(!shares.is_empty() || total == 0);

    let rest = |at: &usize| parts[*at] % QUANTUM as u64;
    let mut order: Vec<_> = (0..shares.len()).collect();
    order.sort_by_key(|at| Reverse(rest(at)));
    for &at in order.iter().cycle() {
        if sum >= total {
            break;
        }
        whole[at] += 1;
        sum += 1;
    }
    order.sort_unstable();
    order.sort_by_key(rest);
    for &at in order.iter().cycle() {
        if sum <= total {
            break;
        }
        if whole[at] > 0 {
            whole[at] -= 1;
            sum -= 1;
        }
    }
    whole
}

/// Splits people into households, and calls `add` for each person in order.
fn settle(kind: HouseholdKind, households: f64, people: u64, mut add: impl FnMut(Age)) {
    let home = members(kind);
    let ages = [home.children, home.youths, home.adults, home.seniors];
    let shares = whole_shares(&ages.map(|count| count * households), people);
    let (grown_up, together) = if home.youths > 0.0 {
        (Age::Youth, home.youths)
    } else if home.seniors > 0.0 {
        (Age::Senior, home.seniors)
    } else {
        (Age::Adult, home.adults)
    };
    // Rounding must not leave anyone in a household of the wrong kind, or children alone.
    let mut children = if home.children > 0.0 { shares[0] } else { 0 };
    let mut grown_ups = people - children;
    if grown_ups == 0 && children > 0 {
        children -= 1;
        grown_ups = 1;
    }
    while grown_ups > 0 {
        let here = grown_ups.min(together as u64);
        grown_ups -= here;
        // The last household takes all children who are left.
        let children_here = if grown_ups > 0 {
            children.min(2)
        } else {
            children
        };
        children -= children_here;
        for _ in 0..here {
            add(grown_up);
        }
        for _ in 0..children_here {
            add(Age::Child);
        }
    }
}

/// Where people are counted together, in the order of the game's texts for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Housed([u8; 14], Band, Reverse<Tenure>),
    Homeless(Band, Reverse<Tenure>, bool, Option<Address>),
}

impl City {
    /// Everyone who lives in a home, with that home, in the order of their numbers.
    pub fn named_people(&self) -> Vec<(usize, Person)> {
        let housed = self.residents.housed();
        let mut groups: Vec<_> = housed
            .iter()
            .map(|(home, &residents)| {
                let place = home.address.before_bar();
                let group = Group::Housed(place, home.band, Reverse(home.tenure));
                (group, Some(*home), residents)
            })
            .collect();
        groups.extend(self.residents.searching().map(|search| {
            let (band, tenure) = (search.band, Reverse(search.wanted));
            let group = Group::Homeless(band, tenure, search.is_displaced, search.from);
            (group, None, search.residents)
        }));
        groups.sort_by_key(|&(group, ..)| group);
        let shares: Vec<_> = groups.iter().map(|&(.., residents)| residents).collect();
        let whole = whole_shares(&shares, self.population as u64);

        // Numbers count through the homes in their own order.
        let mut homes: Vec<_> = groups.iter().zip(whole).collect();
        homes.retain(|((_, home, _), _)| home.is_some());
        homes.sort_by_key(|((_, home, _), _)| *home);
        let mut number = 1;
        let mut named = Vec::new();
        let seed = self.papers.seed as u32;
        let employment = self.employment_rate();
        for ((_, home, _), people) in homes {
            let Some(home) = home.as_ref().copied() else {
                continue;
            };
            let mut households: Vec<_> = self.households.living_in(home).collect();
            households.sort_by_key(|(kind, _)| KINDS.iter().position(|it| it == kind));
            let shares = households.iter().map(|&(kind, count)| count * size(kind));
            let shares = whole_shares(&shares.collect::<Vec<_>>(), people);
            for ((kind, count), people) in households.into_iter().zip(shares) {
                settle(kind, count, people, |age| {
                    let person = Person::new(seed, number, age, employment);
                    named.push((home.address.cell, person));
                    number += 1;
                });
            }
        }
        named
    }

    /// Everyone who lives in a building, in the order of their numbers.
    pub fn people_in(&self, building: usize) -> Vec<Person> {
        let people = self.named_people().into_iter();
        people
            .filter(|(cell, _)| *cell == building)
            .map(|(_, person)| person)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_add_up() {
        assert_eq!(whole_shares(&[1.5, 1.5, 1.0], 4), [2, 1, 1]);
        assert_eq!(whole_shares(&[0.2, 0.3], 0), [0, 0]);
        assert_eq!(whole_shares(&[2.1, 3.9], 4), [1, 3]);
        assert_eq!(whole_shares(&[0.0, 0.0], 3), [2, 1]);
    }

    fn ages(kind: HouseholdKind, households: f64, people: u64) -> Vec<Age> {
        let mut ages = Vec::new();
        settle(kind, households, people, |age| ages.push(age));
        ages
    }

    #[test]
    fn children_never_live_alone() {
        use Age::{Adult, Child};
        assert_eq!(ages(HouseholdKind::Family, 0.3, 1), [Adult]);
        assert_eq!(
            ages(HouseholdKind::SingleParent, 2.0, 5),
            [Adult, Child, Child, Adult, Child]
        );
    }

    #[test]
    fn couples_live_together() {
        assert_eq!(ages(HouseholdKind::SeniorCouple, 1.5, 3), [Age::Senior; 3]);
    }

    #[test]
    fn named_people_are_who_the_homes_list() {
        let city = City::living().ok().unwrap();
        let named = city.named_people();
        assert!(!named.is_empty());
        let mut cells: Vec<_> = named.iter().map(|(cell, _)| *cell).collect();
        cells.sort_unstable();
        cells.dedup();
        for cell in cells {
            let here: Vec<_> = named
                .iter()
                .filter(|(it, _)| *it == cell)
                .map(|(_, person)| *person)
                .collect();
            assert_eq!(city.people_in(cell), here);
        }
    }
}
