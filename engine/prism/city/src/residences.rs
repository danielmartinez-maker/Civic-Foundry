//! Who lives in which building, and what follows from that. `Households` decides it, and this
//! only counts buildings again where somebody changed.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use crate::ecs::{Changes, Column, Keep};
use crate::homes::{Address, BANDS, Band, Home, TENURES, Tenure};
use crate::households::{Group, HouseholdKind, Households, Search};
use crate::people::{ELEMENTARY_SCHOOL, HIGH_SCHOOL, Household, Job};
use crate::service_demand::{Residents, frailty};

/// Those of a kind in the same homes come one after another, in the order of their numbers.
type Resident = (Band, Tenure, HouseholdKind, u32);

/// Who lives in a building, and what is often asked about them.
#[derive(Clone, Debug, Default, PartialEq)]
struct Building {
    /// In order.
    residents: Vec<Resident>,
    groups: Vec<Group>,
    /// The numbers and jobs of all who work.
    jobs: Vec<(u32, Job)>,
}

/// What was counted for one household.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Counted {
    lives_at: Option<(Address, Resident)>,
    people: u32,
    workers: u32,
    is_homeless: bool,
    evicted: Option<Band>,
}

impl Counted {
    fn of(entry: usize, household: &Household, today: i64) -> Self {
        let search = Search::of(household);
        Self {
            lives_at: household.home().map(|it| {
                let resident = (it.band, it.tenure, household.kind, entry as u32);
                (it.address, resident)
            }),
            people: household.members.len() as u32,
            workers: household.workers(today).0,
            is_homeless: search.is_some(),
            evicted: search.filter(|it| it.is_evicted).map(|it| it.band),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Residences {
    counted: Column<Counted>,
    /// In order, without those where nobody lives.
    buildings: BTreeMap<Address, Arc<Building>>,
    addresses: BTreeMap<usize, Address>,
    /// Where someone came, went or changed since the last count.
    changed: BTreeSet<Address>,
    pub people: u32,
    pub homeless: u32,
    pub workers: u32,
    /// By band.
    pub evicted: [u32; 3],
    /// How many of each band have a home.
    pub in_bands: [u32; 3],
    /// How many people live in which homes.
    pub housed: BTreeMap<Home, f64>,
    pub by_cell: BTreeMap<usize, f64>,
    pub needy: BTreeMap<usize, Residents>,
    /// Children who go to elementary school.
    pub pupils: BTreeMap<usize, f64>,
    /// Children who are old enough for a high school.
    pub teenagers: BTreeMap<usize, f64>,
}

impl Residences {
    /// All who have a home, and where they are among the households.
    pub fn at_home(&self) -> impl Iterator<Item = usize> {
        self.buildings
            .values()
            .flat_map(|it| entries(&it.residents))
    }

    /// The buildings where someone lives, in order.
    pub fn addresses(&self) -> impl Iterator<Item = Address> {
        self.buildings.keys().copied()
    }

    pub fn living_at(&self, cell: usize) -> impl Iterator<Item = usize> {
        entries(self.at(cell).map_or(&[], |it| &it.residents))
    }

    /// All groups, in the order of the homes and then of the kinds.
    pub fn groups(&self) -> impl Iterator<Item = Group> {
        self.buildings
            .values()
            .flat_map(|it| it.groups.iter().copied())
    }

    /// The cells where someone lives, in order.
    pub fn cells(&self) -> impl Iterator<Item = usize> {
        self.addresses.keys().copied()
    }

    fn at(&self, cell: usize) -> Option<&Building> {
        Some(self.buildings.get(self.addresses.get(&cell)?)?.as_ref())
    }

    /// The groups in one building, as in `groups`.
    pub fn groups_at(&self, cell: usize) -> &[Group] {
        self.at(cell).map_or(&[], |it| &it.groups)
    }

    /// Those in a building who have a job, with their number.
    pub fn jobs_at(&self, cell: usize) -> &[(u32, Job)] {
        self.at(cell).map_or(&[], |it| &it.jobs)
    }

    fn total(&mut self, it: &Counted, add: impl Fn(&mut u32, u32)) {
        add(&mut self.people, it.people);
        add(&mut self.workers, it.workers);
        if let Some((_, (band, ..))) = it.lives_at {
            add(&mut self.in_bands[band as usize], it.people);
        }
        if it.is_homeless {
            add(&mut self.homeless, it.people);
        }
        if let Some(band) = it.evicted {
            add(&mut self.evicted[band as usize], it.people);
        }
    }

    fn leave(&mut self, (address, resident): (Address, Resident)) {
        let Some(building) = self.buildings.get_mut(&address) else {
            return;
        };
        if let Ok(at) = building.residents.binary_search(&resident) {
            Arc::make_mut(building).residents.remove(at);
        }
        self.changed.insert(address);
    }

    fn enter(&mut self, (address, resident): (Address, Resident)) {
        let building = self.buildings.entry(address).or_default();
        if let Err(at) = building.residents.binary_search(&resident) {
            Arc::make_mut(building).residents.insert(at, resident);
        }
        self.changed.insert(address);
    }

    /// Counts who lives in a building.
    fn count(&mut self, address: Address, households: &Households) {
        let cell = address.cell;
        for band in BANDS {
            for tenure in TENURES {
                self.housed.remove(&Home {
                    address,
                    band,
                    tenure,
                });
            }
        }
        let building = self.buildings.get_mut(&address);
        let Some(building) = building.filter(|it| !it.residents.is_empty()) else {
            self.buildings.remove(&address);
            self.addresses.remove(&cell);
            self.by_cell.remove(&cell);
            self.needy.remove(&cell);
            self.pupils.remove(&cell);
            self.teenagers.remove(&cell);
            return;
        };
        let Building {
            residents,
            groups,
            jobs,
        } = Arc::make_mut(building);
        groups.clear();
        jobs.clear();
        let today = households.today();
        let mut needy = Residents::default();
        let (mut people, mut workers, mut jobless) = (0.0, 0.0, 0.0);
        let (mut pupils, mut teenagers) = (0.0, 0.0);
        for &(band, tenure, kind, entry) in residents.iter() {
            let Some(household) = households.at(entry as usize) else {
                continue;
            };
            let home = Home {
                address,
                band,
                tenure,
            };
            *self.housed.entry(home).or_default() += household.size();
            people += household.size();
            match groups.last_mut() {
                Some(group) if group.home == home && group.kind == kind => {
                    group.households += 1.0;
                    group.people.add(household.ages());
                }
                _ => groups.push(Group {
                    home,
                    kind,
                    households: 1.0,
                    people: *household.ages(),
                }),
            }
            for person in household.members.iter() {
                needy.count += 1.0;
                needy.frailty += frailty(person.health);
                if person.is_worker(today) {
                    jobs.extend(person.job.map(|it| (person.number, it)));
                    workers += 1.0;
                    jobless += f64::from(u8::from(person.job.is_none()));
                }
            }
            if household.ages().children > 0.0 {
                let of = |years: Range<i64>| {
                    let people = household.members.iter();
                    people.filter(|it| years.contains(&it.years(today))).count() as f64
                };
                pupils += of(ELEMENTARY_SCHOOL);
                teenagers += of(HIGH_SCHOOL);
            }
        }
        needy.unemployment = jobless / f64::max(1.0, workers);
        self.addresses.insert(cell, address);
        self.by_cell.insert(cell, people);
        self.needy.insert(cell, needy);
        for (children, count) in [(&mut self.pupils, pupils), (&mut self.teenagers, teenagers)] {
            if count > 0.0 {
                children.insert(cell, count);
            } else {
                children.remove(&cell);
            }
        }
    }
}

fn entries(residents: &[Resident]) -> impl Iterator<Item = usize> {
    residents.iter().map(|it| it.3 as usize)
}

impl Keep<Households> for Residences {
    fn changes(households: &Households) -> Vec<&Changes> {
        vec![households.lives()]
    }

    fn entries(households: &Households) -> usize {
        households.entries()
    }

    fn renew(&mut self, households: &Households, entry: usize) {
        let household = households.at(entry);
        let new = household.map_or_else(Counted::default, |it| {
            Counted::of(entry, it, households.today())
        });
        while self.counted.len() <= entry {
            self.counted.push(Counted::default());
        }
        let old = self.counted[entry];
        if old != new {
            self.counted.put(entry, new);
        }
        self.total(&old, |sum, count| *sum -= count);
        self.total(&new, |sum, count| *sum += count);
        if old.lives_at == new.lives_at {
            self.changed.extend(new.lives_at.map(|it| it.0));
            return;
        }
        if let Some(home) = old.lives_at {
            self.leave(home);
        }
        if let Some(home) = new.lives_at {
            self.enter(home);
        }
    }

    fn finish(&mut self, households: &Households) {
        for address in std::mem::take(&mut self.changed) {
            self.count(address, households);
        }
    }
}

#[cfg(test)]
mod tests {
    use prism_world::random::SeededRandom;

    use super::*;
    use crate::ecs::Kept;
    use crate::people::Place;

    fn counted(households: &Households) -> Residences {
        Kept::<Residences>::default().of(households).clone()
    }

    #[test]
    fn what_is_counted_again_equals_a_new_count() {
        let mut random = SeededRandom::new(5);
        let mut below = |most: usize| (random.next_f64() * most as f64) as usize;
        let mut households = Households::new(3);
        households.arrive(1_500, 0);
        let mut kept = Kept::<Residences>::default();
        let mut most = 0;
        for step in 0..3_000 {
            let there: Vec<_> = households.enumerate().map(|it| it.0).collect();
            let entry = there[below(there.len())];
            match below(6) {
                0 | 1 => {
                    let household = households.change(entry).unwrap();
                    household.place = match below(5) {
                        0 => Place::Searching { lost: None },
                        1 => Place::Searching {
                            lost: Some((Address::new(3, 20), true)),
                        },
                        _ => Place::Home(Address::new(below(60), 20)),
                    };
                    household.tenure = TENURES[below(2)];
                }
                2 => {
                    let household = households.change(entry).unwrap();
                    let person = household.members.iter_mut().next().unwrap();
                    person.job = person.job.is_none().then_some(Job::City);
                    person.health = below(100) as u8;
                }
                3 => drop(households.remove(entry)),
                4 => drop(households.displace(below(60))),
                _ => {
                    let home = Home {
                        address: Address::new(below(60), 20),
                        band: BANDS[below(3)],
                        tenure: TENURES[below(2)],
                    };
                    households.add_household(Some(home), &[44, 41, 15, 8]);
                }
            }
            if step % 100 == 0 {
                households.tidy();
            }
            if step % 7 == 0 {
                assert_eq!(kept.of(&households), &counted(&households), "step {step}");
                most = most.max(kept.of(&households).buildings.len());
            }
        }
        assert!(most > 30);
        let now = kept.of(&households);
        assert!(!now.pupils.is_empty() && !now.teenagers.is_empty());
        assert!(now.evicted.iter().sum::<u32>() > 0);
        let homes: Vec<_> = households
            .at_home()
            .map(|(home, it)| (home, it.kind, it.number))
            .collect();
        assert!(homes.is_sorted());
        let people = households.all().map(|it| it.members.len() as u32).sum();
        assert_eq!((now.people, homes.len()), (people, now.at_home().count()));
    }

    #[test]
    fn copies_share_buildings_where_nobody_changed() {
        let mut households = Households::new(3);
        for cell in 0..40 {
            for tenure in TENURES {
                let address = Address::new(cell, 20);
                let band = Band::Middle;
                let home = Home {
                    address,
                    band,
                    tenure,
                };
                households.add_household(Some(home), &[30]);
            }
        }
        let mut kept = Kept::<Residences>::default();
        let before = kept.of(&households).clone();
        households.displace(7);
        let after = kept.of(&households);
        let shared = before.buildings.iter().filter(|(address, it)| {
            let now = after.buildings.get(address);
            now.is_some_and(|now| Arc::ptr_eq(now, it))
        });
        assert_eq!(shared.count(), 39);
        assert_eq!((after.homeless, after.by_cell.len()), (2, 39));
    }
}
