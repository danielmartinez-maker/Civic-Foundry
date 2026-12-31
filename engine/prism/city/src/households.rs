//! Households: who lives together and where, what they earn, and what they save.
//!
//! This is the only place that knows who lives in the city. `Residents` finds homes for
//! them, `life` lets them grow older, and the labor market gives them jobs. How many people
//! there are, and of what kind, is counted from them.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::{Arc, OnceLock};

pub use prism_domain::households::HouseholdKind;
use prism_domain::households::{LifeEvents, Relocations};
use prism_domain::js_math::{is_safe_integer, round};
use prism_domain::mobility::SavedMoves;
use prism_domain::people::{
    SavedHousehold, SavedLoss, SavedOccupation, SavedPerson, SavedResidents,
};
use prism_world::drainage::Grid;
use serde::Serialize;

use crate::economy::labor::Worker;
use crate::homes::{Address, BANDS, Band, BandProfile, Home, Incomes, Room, TENURES, Tenure};
use prism_domain::people::Month;

use crate::household_books::{Books, Party};
use crate::life::OLDEST;
use crate::mobility::{Chances, above, below};
use crate::people::{
    Age, Ages, CAR, ELEMENTARY_SCHOOL, Education, Event, HIGH_SCHOOL, Household, Job, MOST_MEMBERS,
    Members, Person, Place, REACH, TICKS_PER_YEAR, draw, happens,
};
use crate::service_demand::{Residents, frailty};

/// In the order in which they move to the city.
pub(crate) const KINDS: [HouseholdKind; 7] = [
    HouseholdKind::YoungSingle,
    HouseholdKind::Single,
    HouseholdKind::Couple,
    HouseholdKind::Family,
    HouseholdKind::SingleParent,
    HouseholdKind::SeniorSingle,
    HouseholdKind::SeniorCouple,
];

/// Who is in a household of a kind on average when it moves to the city.
pub(crate) const fn usual_members(kind: HouseholdKind) -> Ages {
    const fn of(children: f64, youths: f64, adults: f64, seniors: f64) -> Ages {
        Ages {
            children,
            youths,
            adults,
            seniors,
        }
    }
    match kind {
        HouseholdKind::YoungSingle => of(0.0, 1.0, 0.0, 0.0),
        HouseholdKind::Single => of(0.0, 0.0, 1.0, 0.0),
        HouseholdKind::Couple => of(0.0, 0.0, 2.0, 0.0),
        HouseholdKind::Family => of(2.0, 0.0, 2.0, 0.0),
        HouseholdKind::SingleParent => of(1.5, 0.0, 1.0, 0.0),
        HouseholdKind::SeniorSingle => of(0.0, 0.0, 0.0, 1.0),
        HouseholdKind::SeniorCouple => of(0.0, 0.0, 0.0, 2.0),
    }
}

/// How households of a band live.
pub(crate) struct Habits {
    /// Share of the households that arrive, in the order of `KINDS`.
    pub mix: [f64; 7],
    /// Share of the youths and older people with basic, secondary and tertiary
    /// education.
    pub education: [f64; 3],
    /// Share of the income that goes to anything but housing.
    living_costs: f64,
    /// Months of income that a new household has saved.
    saved_months: f64,
    /// Cars for each grown-up, of whom at most two have one.
    cars: f64,
}

pub(crate) const fn habits(band: Band) -> &'static Habits {
    match band {
        Band::Lower => &Habits {
            mix: [0.14, 0.18, 0.1, 0.18, 0.16, 0.14, 0.1],
            education: [0.5, 0.4, 0.1],
            living_costs: 0.55,
            saved_months: 4.0,
            cars: 0.55,
        },
        Band::Middle => &Habits {
            mix: [0.1, 0.16, 0.18, 0.28, 0.08, 0.08, 0.12],
            education: [0.2, 0.5, 0.3],
            living_costs: 0.5,
            saved_months: 10.0,
            cars: 0.85,
        },
        Band::Upper => &Habits {
            mix: [0.06, 0.14, 0.22, 0.32, 0.04, 0.08, 0.14],
            education: [0.05, 0.35, 0.6],
            living_costs: 0.4,
            saved_months: 30.0,
            cars: 0.95,
        },
    }
}

/// Cars that the grown-ups of one household share at most.
const MOST_CARS: usize = 2;
/// Share of the youths who study.
pub(crate) const STUDYING_SHARE: f64 = 0.35;
/// Share of the usual income that is left when nobody has work.
const JOBLESS_INCOME: f64 = 0.35;
const TICKS_PER_MONTH: f64 = 50.0;
const MOST_EVENTS_PER_MONTH: f64 = 1e7;
const MOST_EVENTS: f64 = 1e12;
const PENSION: f64 = 0.6;

pub(crate) const MONTH: f64 = 1.0 / 12.0;
/// How much banks lend to owners of homes, in months of usual income.
const MONTHS_OF_CREDIT: f64 = 12.0;
/// Nobody owns or owes more, in cents.
pub(crate) const MOST_MONEY: i64 = 1_000_000_000_000;
/// Numbers in saves are not higher, so that they never run out.
const MOST_NUMBERS: u32 = 1 << 31;

/// What a household that moves to the city has saved, in cents.
pub(crate) fn first_savings(band: Band) -> i64 {
    let income = BandProfile::of(band).monthly_income;
    cents(income * habits(band).saved_months)
}

fn cents(dollars: f64) -> i64 {
    round(dollars * 100.0) as i64
}

/// Share of the people of a band who arrive in each kind of household.
pub(crate) fn arriving_shares(band: Band) -> [f64; 7] {
    let mut people = habits(band).mix;
    for (share, kind) in people.iter_mut().zip(KINDS) {
        *share *= usual_members(kind).count();
    }
    let total = people.iter().fold(0.0, |sum, share| sum + share);
    people.map(|share| share / total)
}

/// Households of one kind in the same homes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
    pub home: Home,
    pub kind: HouseholdKind,
    pub households: f64,
    /// Everyone who lives in them.
    pub people: Ages,
}

/// How households get by in a month, in dollars.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Means<'a> {
    pub home: Home,
    pub household: &'a Household,
    pub income: f64,
    pub savings: f64,
    pub debt: f64,
    /// Share of those who work or look for work that found none, from 0.
    pub jobless: f64,
}

/// People without a home. Those who lost theirs come first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Search {
    pub band: Band,
    pub is_displaced: bool,
    pub is_evicted: bool,
}

impl Search {
    fn of(household: &Household) -> Option<Self> {
        match household.place {
            Place::Home(_) => None,
            Place::Searching { lost } => Some(Self {
                band: household.band,
                is_displaced: lost.is_some(),
                is_evicted: lost.is_some_and(|(_, evicted)| evicted),
            }),
        }
    }
}

/// How many households would move to another income group in a year.
pub(crate) struct Mover {
    number: u32,
    pub rising: f64,
    pub falling: f64,
}

/// Counts that follow from the households. They are made when somebody asks.
#[derive(Debug, Default)]
struct Index {
    /// Where in the list those with a home are, in the order of the homes, of the kinds and
    /// of their numbers.
    at_home: Vec<u32>,
    /// The parts of that list by cell.
    cells: BTreeMap<usize, (u32, u32)>,
    housed: BTreeMap<Home, f64>,
    people: u32,
    homeless: u32,
    /// By band.
    evicted: [u32; 3],
    workers: u32,
}

impl Index {
    fn of(all: &[Household], today: i64) -> Self {
        let mut index = Self::default();
        let mut at_home = Vec::with_capacity(all.len());
        for (at, household) in (0..).zip(all) {
            let size = household.members.len() as u32;
            index.people += size;
            index.workers += household.workers(today).0;
            if let Some(home) = household.home() {
                at_home.push(((home, household.kind), at));
            } else {
                index.homeless += size;
                if Search::of(household).is_some_and(|it| it.is_evicted) {
                    index.evicted[household.band as usize] += size;
                }
            }
        }
        // The list is in the order of the numbers.
        at_home.sort_unstable();
        for (position, &((home, _), at)) in (0..).zip(&at_home) {
            *index.housed.entry(home).or_default() += all[at as usize].size();
            let part = index.cells.entry(home.address.cell);
            part.or_insert((position, position)).1 = position + 1;
        }
        index.at_home = at_home.into_iter().map(|(_, at)| at).collect();
        index
    }
}

/// Saved households that cannot be: with impossible people or money, in a home that has no
/// room for them, or with numbers that are not in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidHouseholds;

#[derive(Clone, Debug)]
pub struct Households {
    /// In the order of their numbers. Copies of a city share it until one changes.
    all: Arc<Vec<Household>>,
    pub(crate) next_household: u32,
    pub(crate) next_person: u32,
    /// People who are still to come, or to go if it is below zero.
    pub(crate) flow: i64,
    /// Households that ever moved to the city.
    pub(crate) formed: u64,
    pub(crate) events: LifeEvents,
    pub(crate) last_month_tick: i64,
    pub(crate) last_settled_tick: i64,
    pub(crate) seed: u32,
    /// Whether all just came and still look for their first home. That is over before the
    /// city is saved.
    pub(crate) are_new: bool,
    /// Where the money of everyone comes from and goes to.
    pub(crate) books: Books,
    index: OnceLock<Arc<Index>>,
}

impl Households {
    pub(crate) fn new(seed: u32) -> Self {
        Self {
            all: Arc::default(),
            next_household: 1,
            next_person: 1,
            flow: 0,
            formed: 0,
            events: LifeEvents::default(),
            last_month_tick: -1,
            last_settled_tick: -1,
            seed,
            are_new: false,
            books: Books::default(),
            index: OnceLock::new(),
        }
    }

    /// `room_at` tells how many residents a building in use has room for, if it is
    /// residential. `is_firm` tells whether a firm with that number ever was.
    pub fn load(
        saved: &SavedResidents,
        seed: u32,
        grid: &Grid,
        tick: u64,
        room_at: impl Fn(usize) -> Option<Room>,
        is_firm: impl Fn(u64) -> bool,
    ) -> Result<Self, InvalidHouseholds> {
        let mut loaded = Self::new(seed);
        loaded.next_household = saved.next_household;
        loaded.next_person = saved.next_person;
        loaded.flow = saved.flow;
        loaded.formed = saved.formed_households;
        loaded.events = saved.events;
        loaded.last_month_tick = saved.last_month_tick;
        loaded.last_settled_tick = saved.last_settled_tick;
        let today = loaded.today();
        let is_past = |past: i64| past >= -1 && past <= tick as i64;
        let is_valid = is_past(saved.last_month_tick)
            && is_past(saved.last_settled_tick)
            && saved.flow.unsigned_abs() <= u64::from(u32::MAX)
            && saved.formed_households <= u64::from(saved.next_household)
            && saved.next_household <= MOST_NUMBERS
            && saved.next_person <= MOST_NUMBERS
            && can_have_happened(&saved.events, saved.last_month_tick)
            && saved.households.is_sorted_by(|a, b| a.number < b.number)
            && saved
                .households
                .iter()
                .all(|it| (1..saved.next_household).contains(&it.number));
        if !is_valid {
            return Err(InvalidHouseholds);
        }
        let oldest_birth = today - (OLDEST + 1) * TICKS_PER_YEAR;
        let person = |it: &SavedPerson| {
            let &SavedPerson(number, birth, education, health, occupation, since) = it;
            let person = Person {
                number,
                birth,
                education,
                health,
                studies: occupation == SavedOccupation::Studies,
                job: match occupation {
                    SavedOccupation::None | SavedOccupation::Studies => None,
                    SavedOccupation::City => Some(Job::City),
                    SavedOccupation::Firm(number) => Some(Job::Firm(number)),
                },
                since,
            };
            let does_exist = match person.job {
                Some(Job::Firm(number)) => is_firm(number),
                _ => true,
            };
            let is_valid = (1..saved.next_person).contains(&number)
                && (oldest_birth..=tick as i64).contains(&birth)
                && person.years(today) <= OLDEST
                && health <= 100
                && since <= tick
                && does_exist
                && (person.job.is_none() || person.is_worker(today))
                && (!person.studies || person.age(today) == Age::Youth);
            is_valid.then_some(person).ok_or(InvalidHouseholds)
        };
        let mut all = Vec::with_capacity(saved.households.len());
        let mut numbers = Vec::new();
        for it in &saved.households {
            let address = |name: &str| Address::parse(name, grid).ok_or(InvalidHouseholds);
            let place = match (&it.building_id, &it.lost) {
                (Some(name), None) => Place::Home(address(name)?),
                (None, None) => Place::Searching { lost: None },
                (None, Some(lost)) => Place::Searching {
                    lost: Some((address(&lost.building_id)?, lost.evicted)),
                },
                (Some(_), Some(_)) => return Err(InvalidHouseholds),
            };
            let mut members = Members::default();
            for it in &it.people {
                members.add(person(it)?);
                numbers.push(it.0);
            }
            let is_money = |cents: i64| (0..=MOST_MONEY).contains(&cents);
            let household = Household {
                savings: it.savings,
                debt: it.debt,
                ..Household::new(it.number, (it.band, it.tenure), place, members, today)
            };
            let has_grown_ups = household.ages.count() > household.ages.children;
            let is_whole = it.people.len() <= MOST_MEMBERS;
            if !is_money(it.savings) || !is_money(it.debt) || !has_grown_ups || !is_whole {
                return Err(InvalidHouseholds);
            }
            all.push(household);
        }
        numbers.sort_unstable();
        if !numbers.is_sorted_by(|a, b| a < b) {
            return Err(InvalidHouseholds);
        }
        loaded.all = Arc::new(all);
        loaded.books =
            Books::load(saved.books.as_ref(), loaded.wealth()).map_err(|_| InvalidHouseholds)?;
        for home in loaded.housed().keys() {
            let room = room_at(home.address.cell).ok_or(InvalidHouseholds)?;
            if loaded.residents_of(home.address, home.tenure) > room.of_tenure(home.tenure) {
                return Err(InvalidHouseholds);
            }
        }
        Ok(loaded)
    }

    /// `relocations` are the moves that `Residents` counted.
    pub fn saved(&self, relocations: Relocations) -> SavedResidents {
        let person = |it: &Person| {
            let occupation = match it.job {
                _ if it.studies => SavedOccupation::Studies,
                None => SavedOccupation::None,
                Some(Job::City) => SavedOccupation::City,
                Some(Job::Firm(number)) => SavedOccupation::Firm(number),
            };
            SavedPerson(
                it.number,
                it.birth,
                it.education,
                it.health,
                occupation,
                it.since,
            )
        };
        let household = |it: &Household| {
            let (building_id, lost) = match it.place {
                Place::Home(address) => (Some(address.building_id()), None),
                Place::Searching { lost } => {
                    let lost = lost.map(|(address, evicted)| SavedLoss {
                        building_id: address.building_id(),
                        evicted,
                    });
                    (None, lost)
                }
            };
            SavedHousehold {
                number: it.number,
                band: it.band,
                tenure: it.tenure,
                building_id,
                lost,
                savings: it.savings,
                debt: it.debt,
                people: it.members.iter().map(person).collect(),
            }
        };
        SavedResidents {
            households: self.all.iter().map(household).collect(),
            next_household: self.next_household,
            next_person: self.next_person,
            flow: self.flow,
            formed_households: self.formed,
            relocations,
            events: self.events,
            last_month_tick: self.last_month_tick,
            last_settled_tick: self.last_settled_tick,
            books: self.books.saved(),
        }
    }

    /// The tick for which the age of everyone counts. People only grow older each month.
    pub(crate) fn today(&self) -> i64 {
        self.last_month_tick.max(0)
    }

    fn index(&self) -> &Index {
        let index = || Arc::new(Index::of(&self.all, self.today()));
        self.index.get_or_init(index)
    }

    /// For changes of who lives where, who they are or what they do.
    pub(crate) fn change(&mut self) -> &mut Vec<Household> {
        self.index = OnceLock::new();
        Arc::make_mut(&mut self.all)
    }

    /// For changes of what they own and owe, which nothing is counted from.
    fn money(&mut self) -> &mut Vec<Household> {
        Arc::make_mut(&mut self.all)
    }

    /// In the order of their numbers.
    pub fn all(&self) -> &[Household] {
        &self.all
    }

    pub fn find(&self, number: u32) -> Option<&Household> {
        let at = self.all.binary_search_by_key(&number, |it| it.number);
        at.ok().map(|at| &self.all[at])
    }

    /// Those with a home, in the order of the homes. In the same homes, those of the same
    /// kind come one after another.
    pub fn at_home(&self) -> impl Iterator<Item = (Home, &Household)> {
        self.these(&self.index().at_home)
    }

    /// Those who live in a building.
    pub fn living_at(&self, cell: usize) -> impl Iterator<Item = (Home, &Household)> {
        let index = self.index();
        let part = index.cells.get(&cell).copied().unwrap_or_default();
        self.these(&index.at_home[part.0 as usize..part.1 as usize])
    }

    fn these<'a>(&'a self, places: &'a [u32]) -> impl Iterator<Item = (Home, &'a Household)> {
        let households = places.iter().map(|&at| &self.all[at as usize]);
        households.filter_map(|it| Some((it.home()?, it)))
    }

    /// Those with a home, together with others of the same kind in the same homes.
    pub fn groups(&self) -> impl Iterator<Item = Group> {
        let mut households = self.at_home().peekable();
        std::iter::from_fn(move || {
            let (home, first) = households.next()?;
            let mut group = Group {
                home,
                kind: first.kind,
                households: 1.0,
                people: first.ages,
            };
            while let Some((_, more)) =
                households.next_if(|(other, it)| *other == home && it.kind == group.kind)
            {
                group.households += 1.0;
                group.people.add(&more.ages);
            }
            Some(group)
        })
    }

    /// Everyone in the city.
    pub fn people(&self) -> f64 {
        f64::from(self.index().people)
    }

    pub fn homeless(&self) -> f64 {
        f64::from(self.index().homeless)
    }

    /// How many people work or look for work.
    pub fn workforce(&self) -> u64 {
        u64::from(self.index().workers)
    }

    /// How many people live in which homes, in the order of the homes.
    pub fn housed(&self) -> &BTreeMap<Home, f64> {
        &self.index().housed
    }

    /// How many people of a band lost their home because of their rent and have none yet.
    pub fn evicted(&self, band: Band) -> f64 {
        f64::from(self.index().evicted[band as usize])
    }

    /// How many without a home are in each band.
    pub(crate) fn homeless_by_band(&self) -> [f64; 3] {
        let mut people = [0.0; 3];
        if self.homeless() > 0.0 {
            for household in self.all.iter() {
                if let Some(search) = Search::of(household) {
                    people[search.band as usize] += household.size();
                }
            }
        }
        people
    }

    /// Residents in a building's homes of one tenure.
    pub(crate) fn residents_of(&self, address: Address, tenure: Tenure) -> f64 {
        BANDS.iter().fold(0.0, |sum, &band| {
            sum + self.living_in(&Home {
                address,
                band,
                tenure,
            })
        })
    }

    pub fn in_band(&self, address: Address, band: Band) -> f64 {
        TENURES.iter().fold(0.0, |sum, &tenure| {
            sum + self.living_in(&Home {
                address,
                band,
                tenure,
            })
        })
    }

    fn living_in(&self, home: &Home) -> f64 {
        self.housed().get(home).copied().unwrap_or(0.0)
    }

    /// How many people live in a building.
    pub fn people_at(&self, cell: usize) -> f64 {
        self.living_at(cell)
            .fold(0.0, |sum, (_, it)| sum + it.size())
    }

    /// How many people live in each building.
    pub(crate) fn people_by_cell(&self) -> BTreeMap<usize, f64> {
        let mut people = BTreeMap::new();
        for (home, count) in self.housed() {
            *people.entry(home.address.cell).or_default() += count;
        }
        people
    }

    /// What decides how much help residents need, by cell.
    pub(crate) fn needy(&self) -> BTreeMap<usize, Residents> {
        let today = self.today();
        let mut cells: BTreeMap<usize, (Residents, [f64; 2])> = BTreeMap::new();
        for (home, it) in self.at_home() {
            let (residents, [workers, jobless]) = cells.entry(home.address.cell).or_default();
            for person in it.members.iter() {
                residents.count += 1.0;
                residents.frailty += frailty(person.health);
                if person.is_worker(today) {
                    *workers += 1.0;
                    *jobless += f64::from(u8::from(person.job.is_none()));
                }
            }
        }
        let cells = cells.into_iter();
        let cells = cells.map(|(cell, (mut residents, [workers, jobless]))| {
            residents.unemployment = jobless / f64::max(1.0, workers);
            (cell, residents)
        });
        cells.collect()
    }

    /// Children who go to elementary school, by cell.
    pub fn pupils(&self) -> BTreeMap<usize, f64> {
        self.children_of(ELEMENTARY_SCHOOL)
    }

    /// Children who are old enough for a high school, by cell.
    pub fn teenagers(&self) -> BTreeMap<usize, f64> {
        self.children_of(HIGH_SCHOOL)
    }

    /// Children of an age in years, by cell.
    fn children_of(&self, years: Range<i64>) -> BTreeMap<usize, f64> {
        let today = self.today();
        let mut children = BTreeMap::new();
        for (home, it) in self.at_home() {
            if it.ages.children > 0.0 {
                let people = it.members.iter();
                let count = people.filter(|it| years.contains(&it.years(today))).count();
                if count > 0 {
                    *children.entry(home.address.cell).or_insert(0.0) += count as f64;
                }
            }
        }
        children
    }

    /// Adds a household with people of these ages in years. Without a home, they look for one
    /// to rent.
    #[cfg(test)]
    pub(crate) fn add_household(&mut self, home: Option<Home>, years: &[i64]) -> u32 {
        let today = self.today();
        let mut members = Members::default();
        for years in years {
            members.add(Person {
                number: self.next_person,
                birth: today - years * TICKS_PER_YEAR,
                health: 90,
                ..Person::NOBODY
            });
            self.next_person += 1;
        }
        let number = self.next_household;
        self.next_household += 1;
        let place = home.map_or(Place::Searching { lost: None }, |it| {
            Place::Home(it.address)
        });
        let who = home.map_or((Band::Lower, Tenure::Renter), |it| (it.band, it.tenure));
        let household = Household::new(number, who, place, members, today);
        self.change().push(household);
        number
    }

    /// What everyone has less what they owe, in cents.
    pub(crate) fn wealth(&self) -> i64 {
        self.all.iter().map(|it| it.savings - it.debt).sum()
    }

    /// Money that comes from nowhere.
    #[cfg(test)]
    pub(crate) fn plant_savings(&mut self, cents: i64) {
        self.money()[0].savings += cents;
    }

    /// Lets nobody owe anything.
    #[cfg(test)]
    pub(crate) fn forgive(&mut self) {
        for household in self.money() {
            household.debt = 0;
        }
    }

    /// Everyone who works or looks for work, in the order of the households. `hire` tells
    /// them what they found. `place` gives the column and row of a building.
    #[cfg(test)]
    pub(crate) fn workers(&self, place: impl Fn(usize) -> (usize, usize)) -> Vec<Worker> {
        self.workers_except(place, &BTreeSet::new())
    }

    /// The same, without those who stay home for a child.
    pub(crate) fn workers_except(
        &self,
        place: impl Fn(usize) -> (usize, usize),
        staying: &BTreeSet<u32>,
    ) -> Vec<Worker> {
        let today = self.today();
        let mut workers = Vec::with_capacity(self.index().workers as usize);
        for household in self.all.iter() {
            let home = household.home().map(|it| place(it.address.cell));
            let looking = household.members.iter().filter(|it| it.is_worker(today));
            for person in looking.filter(|it| !staying.contains(&it.number)) {
                workers.push(Worker {
                    home,
                    skill: person.education,
                    reach: draw(self.seed, person.number, REACH),
                    job: person.job,
                    since: person.since,
                });
            }
        }
        workers
    }

    /// How many who work or look for work and have this education live in each building.
    pub(crate) fn workers_with(&self, education: Education) -> BTreeMap<usize, f64> {
        let today = self.today();
        let mut workers = BTreeMap::new();
        for (home, household) in self.at_home() {
            let able = household.members.iter();
            let able = able.filter(|it| it.is_worker(today) && it.education == education);
            let count = able.count();
            if count > 0 {
                *workers.entry(home.address.cell).or_insert(0.0) += count as f64;
            }
        }
        workers
    }

    /// Gives the workers these jobs, in the order of `workers`.
    #[cfg(test)]
    pub(crate) fn hire(&mut self, jobs: &[Option<Job>], tick: u64) {
        self.hire_except(jobs, tick, &BTreeSet::new());
    }

    /// The same, and those who stay home for a child have no job.
    pub(crate) fn hire_except(&mut self, jobs: &[Option<Job>], tick: u64, staying: &BTreeSet<u32>) {
        let today = self.today();
        // Who has a job changes no count.
        let people = self.money().iter_mut().flat_map(|it| it.members.iter_mut());
        let mut jobs = jobs.iter();
        for person in people.filter(|it| it.is_worker(today)) {
            let job = if staying.contains(&person.number) {
                None
            } else if let Some(&job) = jobs.next() {
                job
            } else {
                break;
            };
            if person.job != job {
                person.job = job;
                person.since = tick;
            }
        }
    }

    /// Takes the jobs at these firms from those who have them.
    pub(crate) fn dismiss(&mut self, tick: u64, is_gone: impl Fn(u64) -> bool) {
        let works_there =
            |it: &Person| matches!(it.job, Some(Job::Firm(number)) if is_gone(number));
        let mut people = self.all.iter().flat_map(|it| it.members.iter());
        if !people.any(works_there) {
            return;
        }
        let people = self.money().iter_mut().flat_map(|it| it.members.iter_mut());
        for person in people.filter(|it| works_there(it)) {
            person.job = None;
            person.since = tick;
        }
    }

    /// For how many ticks people have been without work, and how many people. The longest
    /// is first.
    pub fn unemployment(&self, tick: u64) -> Vec<(u64, u64)> {
        let today = self.today();
        let mut waiting = BTreeMap::new();
        for person in self.all.iter().flat_map(|it| it.members.iter()) {
            if person.is_worker(today) && person.job.is_none() {
                *waiting.entry(tick - person.since.min(tick)).or_default() += 1;
            }
        }
        waiting.into_iter().rev().collect()
    }

    /// What households with a home have in a month, in the order of the homes.
    pub(crate) fn means(&self, incomes: Incomes) -> impl Iterator<Item = Means<'_>> {
        self.means_if(false, incomes)
    }

    /// The same if everyone who wants to `has_work`.
    pub(crate) fn means_if(
        &self,
        has_work: bool,
        incomes: Incomes,
    ) -> impl Iterator<Item = Means<'_>> {
        let today = self.today();
        self.at_home().map(move |(home, household)| {
            let (workers, employed) = household.workers(today);
            let employed = if has_work { workers } else { employed };
            let usual = BandProfile::of(home.band).monthly_income;
            Means {
                home,
                household,
                income: usual
                    * income_share((workers, employed), household, incomes.factor(home.band))
                    + incomes.for_children(household.ages.children),
                savings: household.savings as f64 / 100.0,
                debt: household.debt as f64 / 100.0,
                jobless: if workers > 0 {
                    f64::from(workers - employed) / f64::from(workers)
                } else {
                    0.0
                },
            }
        })
    }

    /// What a household gets and pays in a month. `None` without a home.
    pub(crate) fn month_of(
        &self,
        household: &Household,
        incomes: Incomes,
        home_cost: impl Fn(Home) -> f64,
    ) -> Option<HouseholdMonth> {
        HouseholdMonth::of(household, self.today(), incomes, home_cost)
    }

    /// Income pays for a home and other things. What is left pays off debts and is
    /// then saved, and what lacks comes from savings and is then borrowed.
    /// `home_cost` is for a month.
    /// Those for homes that `are_public` go to the city.
    pub fn settle_month(
        &mut self,
        tick: u64,
        incomes: Incomes,
        home_cost: impl Fn(Home) -> f64,
        are_public: impl Fn(Home) -> bool,
    ) {
        let today = self.today();
        let mut month = Month::default();
        let mut lost = 0;
        for household in self.money() {
            let Some(own) = HouseholdMonth::of(household, today, incomes, &home_cost) else {
                continue;
            };
            month.wages += own.wages;
            month.support += own.support;
            month.allowance += own.allowance;
            month.living += own.living;
            *match own.home.tenure {
                Tenure::Owner => &mut month.homes,
                Tenure::Renter if are_public(own.home) => &mut month.public_rent,
                Tenure::Renter => &mut month.rent,
            } += own.home_cost;
            let left = own.left();
            let before = household.savings - household.debt;
            if left >= 0 {
                let repaid = household.debt.min(left);
                household.debt -= repaid;
                household.savings = MOST_MONEY.min(household.savings + left - repaid);
            } else {
                pay(household, -left);
            }
            lost += before + left - (household.savings - household.debt);
        }
        self.books.close_month(month);
        self.books.post(Party::Households, Party::Elsewhere, lost);
        self.last_settled_tick = tick as i64;
    }

    /// Lets owners go bankrupt who owe more than they usually earn in a year. The bank takes
    /// their home and never gets back what they owe. They look for one to rent. Returns how
    /// many people lost which homes.
    pub(crate) fn fail_owners(&mut self) -> BTreeMap<Home, f64> {
        let mut lost = BTreeMap::new();
        let owes_too_much = |household: &Household| {
            let home = household.home().filter(|it| it.tenure == Tenure::Owner)?;
            let year = BandProfile::of(home.band).monthly_income * MONTHS_OF_CREDIT;
            (household.debt > cents(year)).then_some(home)
        };
        if self.all.iter().all(|it| owes_too_much(it).is_none()) {
            return lost;
        }
        let (mut written_off, mut count) = (0, 0);
        for household in self.change() {
            let Some(home) = owes_too_much(household) else {
                continue;
            };
            *lost.entry(home).or_default() += household.size();
            written_off += household.debt;
            count += 1;
            household.debt = 0;
            household.tenure = Tenure::Renter;
            household.place = Place::Searching {
                lost: Some((home.address, false)),
            };
        }
        self.books.write_off(written_off, count);
        lost
    }

    /// What renters pay for a month, by the address, in cents.
    pub(crate) fn rents(&self, home_cost: impl Fn(Home) -> f64) -> BTreeMap<Address, i64> {
        let mut rents = BTreeMap::new();
        for (home, _) in self
            .at_home()
            .filter(|(home, _)| home.tenure == Tenure::Renter)
        {
            *rents.entry(home.address).or_insert(0) += home_cost_in_cents(&home_cost, home);
        }
        rents
    }

    /// Where the money of households comes from and goes to.
    pub fn books(&self) -> &Books {
        &self.books
    }

    /// Takes a share of the households out of homes for rent if they owe so much, in
    /// dollars, that `is_case` says so. Returns how many people lost which homes.
    pub(crate) fn evict(
        &mut self,
        tick: u64,
        is_case: impl Fn(Home, f64) -> bool,
        share: f64,
    ) -> BTreeMap<Home, f64> {
        let seed = self.seed;
        let mut lost = BTreeMap::new();
        for household in self.change() {
            let Some(home) = household.home() else {
                continue;
            };
            let is_case = is_case(home, household.debt as f64 / 100.0);
            if is_case && happens(seed, household.number, tick, Event::Eviction, share) {
                *lost.entry(home).or_default() += household.size();
                household.place = Place::Searching {
                    lost: Some((home.address, true)),
                };
            }
        }
        lost
    }

    /// Takes everyone out of a building that goes away. Returns its address and how many
    /// they were, if anyone lived there.
    pub(crate) fn displace(&mut self, cell: usize) -> Option<(Address, f64)> {
        let address = self.living_at(cell).next()?.0.address;
        let mut people = 0.0;
        for household in self.change() {
            if household.place == Place::Home(address) {
                people += household.size();
                household.place = Place::Searching {
                    lost: Some((address, false)),
                };
            }
        }
        Some((address, people))
    }

    /// Makes households leave the city until so many people did, those first that come
    /// first in `order`. Returns how many people left.
    pub(crate) fn send_away(&mut self, people: f64, order: impl Iterator<Item = u32>) -> f64 {
        let mut gone = Vec::new();
        let mut left = 0.0;
        let mut taken = 0;
        for number in order {
            if left >= people {
                break;
            }
            if let Some(household) = self.find(number) {
                left += household.size();
                taken += household.savings - household.debt;
                gone.push(number);
            }
        }
        self.books.post(Party::Households, Party::Elsewhere, taken);
        if !gone.is_empty() {
            gone.sort_unstable();
            self.change()
                .retain(|it| gone.binary_search(&it.number).is_err());
        }
        left
    }

    /// How many households would move to another income group in a year. Nobody rises in
    /// homes that `are_for_low_incomes`.
    pub(crate) fn movers(
        &self,
        chances: &Chances,
        are_for_low_incomes: impl Fn(Home) -> bool,
    ) -> impl Iterator<Item = Mover> {
        let households = self.at_home();
        let households = households.filter(|(_, it)| it.ages.youths + it.ages.adults > 0.0);
        households.map(move |(home, it)| {
            let income = BandProfile::of(it.band).monthly_income;
            let months = |cents: i64| cents as f64 / 100.0 / income;
            let (owed, saved) = (months(it.debt), months(it.savings));
            Mover {
                number: it.number,
                rising: if are_for_low_incomes(home) {
                    0.0
                } else {
                    chances.rising(it.band, owed)
                },
                falling: chances.falling(it.band, owed, saved),
            }
        })
    }

    /// Lets a month pass in which households move to other income groups, with all they own
    /// and owe, and in their homes. Returns how many did.
    pub(crate) fn change_incomes(
        &mut self,
        tick: u64,
        chances: &Chances,
        are_for_low_incomes: impl Fn(Home) -> bool,
    ) -> SavedMoves {
        let mut moves = SavedMoves::default();
        let mut changes = BTreeMap::new();
        for it in self.movers(chances, are_for_low_incomes) {
            let does = |event, chance| happens(self.seed, it.number, tick, event, chance * MONTH);
            if does(Event::Rise, it.rising) {
                moves.risen += 1.0;
                changes.insert(it.number, true);
            } else if does(Event::Fall, it.falling) {
                moves.fallen += 1.0;
                changes.insert(it.number, false);
            }
        }
        if !changes.is_empty() {
            for household in self.change() {
                if let Some(&rises) = changes.get(&household.number) {
                    let step = if rises { above } else { below };
                    household.band = step(household.band);
                }
            }
        }
        moves
    }

    /// Lets households pay for water or sewage from their savings, at a price for each
    /// person in a cell, and borrow what they lack. Returns what all paid.
    pub(crate) fn pay_for_each(&mut self, price: impl Fn(usize) -> f64) -> f64 {
        let (mut paid, mut lost) = (0, 0);
        for household in self.money() {
            if let Some(home) = household.home() {
                let due = cents(price(home.address.cell) * household.size());
                let before = household.savings - household.debt;
                pay(household, due);
                paid += due;
                lost += before - due - (household.savings - household.debt);
            }
        }
        self.books.post(Party::Households, Party::City, paid);
        self.books.post(Party::Households, Party::Elsewhere, lost);
        paid as f64 / 100.0
    }

    /// Everyone with a home.
    pub fn summary(&self) -> PeopleSummary {
        self.summary_staying(&BTreeSet::new())
    }

    /// The same, with those who stay home for a child counted as at home.
    pub fn summary_staying(&self, staying: &BTreeSet<u32>) -> PeopleSummary {
        let mut summary = PeopleSummary {
            life_cycle: self.events,
            ..PeopleSummary::default()
        };
        let today = self.today();
        let (mut savings, mut debt, mut health) = (0, 0, 0.0);
        for (home, household) in self.at_home() {
            summary.households += 1.0;
            summary.by_type.add(household.kind, 1.0);
            let ages = &mut summary.by_age;
            ages.child += household.ages.children;
            ages.youth += household.ages.youths;
            ages.adult += household.ages.adults;
            ages.senior += household.ages.seniors;
            for person in household.members.iter() {
                health += f64::from(person.health);
                let age = person.age(today);
                *match (age, person.job) {
                    (Age::Child, _) => &mut summary.by_status.student,
                    (Age::Senior, _) => &mut summary.by_status.retired,
                    _ if person.studies => &mut summary.by_status.student,
                    _ if person.is_at_home(today) || staying.contains(&person.number) => {
                        &mut summary.by_status.at_home
                    }
                    (_, Some(_)) => &mut summary.by_status.employed,
                    (_, None) => &mut summary.by_status.unemployed,
                } += 1.0;
                if age != Age::Child {
                    let education = &mut summary.by_education;
                    *match person.education {
                        Education::Basic => &mut education.basic,
                        Education::Secondary => &mut education.secondary,
                        Education::Tertiary => &mut education.tertiary,
                    } += 1.0;
                }
            }
            let grown_ups = household.members.iter();
            let drivers = grown_ups.filter(|it| it.age(today) != Age::Child);
            let cars = habits(home.band).cars;
            let cars = drivers
                .take(MOST_CARS)
                .filter(|it| draw(self.seed, it.number, CAR) < cars);
            summary.vehicles += cars.count() as f64;
            savings += household.savings;
            summary.households_in_debt += f64::from(household.debt > 0);
            debt += household.debt;
        }
        let ages = &summary.by_age;
        summary.people = ages.child + ages.youth + ages.adult + ages.senior;
        summary.labor_force = summary.by_status.employed + summary.by_status.unemployed;
        summary.total_debt = debt as f64 / 100.0;
        if summary.households > 0.0 {
            summary.average_household_size = summary.people / summary.households;
            summary.average_savings = savings as f64 / summary.households / 100.0;
            summary.average_health = health / summary.people;
        }
        summary
    }
}

/// Whether so much can have happened to people up to a month that ended.
pub(crate) fn can_have_happened(events: &LifeEvents, last_month_tick: i64) -> bool {
    let Some(months) = months_until(last_month_tick) else {
        return false;
    };
    let most = f64::min((months + 1.0) * MOST_EVENTS_PER_MONTH, MOST_EVENTS);
    let LifeEvents {
        births,
        deaths,
        graduations,
        came_of_age,
        retirements,
        left_home,
    } = *events;
    [
        births,
        deaths,
        graduations,
        came_of_age,
        retirements,
        left_home,
    ]
    .iter()
    .all(|count| (0.0..=most).contains(count))
}

/// Months that ended up to a tick, of which the first is at tick 0. -1 stands for never.
pub(crate) fn months_until(tick: i64) -> Option<f64> {
    if tick == -1 {
        return Some(0.0);
    }
    let is_tick = tick >= 0 && is_safe_integer(tick as f64);
    is_tick.then(|| (tick as f64 / TICKS_PER_MONTH).floor() + 1.0)
}

/// Pays from the savings, and borrows what they lack.
/// What one household gets and pays in a month, in cents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HouseholdMonth {
    pub home: Home,
    /// From work.
    pub wages: i64,
    /// Pensions, grants, and what those without work get.
    pub support: i64,
    /// For children.
    pub allowance: i64,
    pub living: i64,
    pub home_cost: i64,
}

impl HouseholdMonth {
    fn of(
        household: &Household,
        today: i64,
        incomes: Incomes,
        home_cost: impl Fn(Home) -> f64,
    ) -> Option<Self> {
        let home = household.home()?;
        let (workers, employed) = household.workers(today);
        let usual = BandProfile::of(home.band).monthly_income;
        let share = income_share((workers, employed), household, incomes.factor(home.band));
        let earned = cents(usual * share);
        // Those without work get something, and those with some get the rest for it.
        let support = if workers == 0 {
            earned
        } else {
            let idle = f64::from(workers - employed) / f64::from(workers);
            earned.min(cents(usual * JOBLESS_INCOME * idle))
        };
        let allowance = cents(incomes.for_children(household.ages.children));
        let income = earned + allowance;
        Some(Self {
            home,
            wages: earned - support,
            support,
            allowance,
            living: cents(income as f64 / 100.0 * habits(home.band).living_costs),
            home_cost: home_cost_in_cents(home_cost, home),
        })
    }

    pub fn income(&self) -> i64 {
        self.wages + self.support + self.allowance
    }

    /// What is left at the end. Below zero if savings or banks must pay.
    pub fn left(&self) -> i64 {
        self.income() - self.living - self.home_cost
    }
}

fn home_cost_in_cents(home_cost: impl Fn(Home) -> f64, home: Home) -> i64 {
    cents(f64::max(0.0, home_cost(home)))
}

fn pay(household: &mut Household, due: i64) {
    let drawn = household.savings.min(due);
    household.savings -= drawn;
    household.debt = MOST_MONEY.min(household.debt + due - drawn);
}

/// What a household earns, as a share of the usual income of its band. Work brings `factor`
/// times as much as usual, to each who has some.
fn income_share((workers, employed): (u32, u32), household: &Household, factor: f64) -> f64 {
    if workers > 0 {
        let at_work = f64::from(employed) / f64::from(workers);
        JOBLESS_INCOME + (1.0 - JOBLESS_INCOME) * at_work * factor
    } else if household.members.iter().any(|it| !it.studies) {
        // Those who are old or cannot work.
        PENSION
    } else {
        // Students live off grants.
        JOBLESS_INCOME
    }
}

/// Everyone with a home.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeopleSummary {
    pub households: f64,
    pub people: f64,
    pub average_household_size: f64,
    pub by_type: ByKind,
    pub by_age: ByAge,
    pub by_education: ByEducation,
    pub by_status: ByStatus,
    pub labor_force: f64,
    /// From 0 to 100.
    pub average_health: f64,
    pub vehicles: f64,
    pub average_savings: f64,
    pub households_in_debt: f64,
    pub total_debt: f64,
    pub life_cycle: LifeEvents,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ByKind {
    pub young_single: f64,
    pub single: f64,
    pub couple: f64,
    pub family: f64,
    pub single_parent: f64,
    pub senior_single: f64,
    pub senior_couple: f64,
}

impl ByKind {
    /// In the order of the fields.
    pub fn list(&self) -> [(HouseholdKind, f64); 7] {
        [
            (HouseholdKind::YoungSingle, self.young_single),
            (HouseholdKind::Single, self.single),
            (HouseholdKind::Couple, self.couple),
            (HouseholdKind::Family, self.family),
            (HouseholdKind::SingleParent, self.single_parent),
            (HouseholdKind::SeniorSingle, self.senior_single),
            (HouseholdKind::SeniorCouple, self.senior_couple),
        ]
    }

    fn add(&mut self, kind: HouseholdKind, households: f64) {
        *match kind {
            HouseholdKind::YoungSingle => &mut self.young_single,
            HouseholdKind::Single => &mut self.single,
            HouseholdKind::Couple => &mut self.couple,
            HouseholdKind::Family => &mut self.family,
            HouseholdKind::SingleParent => &mut self.single_parent,
            HouseholdKind::SeniorSingle => &mut self.senior_single,
            HouseholdKind::SeniorCouple => &mut self.senior_couple,
        } += households;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ByAge {
    pub child: f64,
    pub youth: f64,
    pub adult: f64,
    pub senior: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ByEducation {
    pub basic: f64,
    pub secondary: f64,
    pub tertiary: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ByStatus {
    pub student: f64,
    pub employed: f64,
    pub unemployed: f64,
    /// Those who could work and do not look for it.
    pub at_home: f64,
    pub retired: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes::Address;

    fn home(cell: usize, tenure: Tenure) -> Home {
        Home {
            address: Address::new(cell, 10),
            band: Band::Middle,
            tenure,
        }
    }

    fn some() -> Households {
        let mut households = Households::new(7);
        households.add_household(Some(home(3, Tenure::Renter)), &[40, 38, 9, 4]);
        households.add_household(Some(home(2, Tenure::Owner)), &[70]);
        households.add_household(None, &[30, 2]);
        households.add_household(Some(home(3, Tenure::Renter)), &[44, 45, 17]);
        households.add_household(Some(home(3, Tenure::Owner)), &[20]);
        households
    }

    #[test]
    fn derived_cohorts_equal_agent_counts() {
        let mut arrived = Households::new(5);
        arrived.arrive(5_000, 0);
        for household in arrived.change() {
            let cell = household.number as usize % 97;
            household.place = Place::Home(Address::new(cell, 10));
        }
        for households in [some(), arrived] {
            let everyone = || households.all().iter();
            let size = |it: &Household| it.members.len() as f64;
            assert_eq!(households.people(), everyone().map(size).sum::<f64>());
            let at_home = || everyone().filter(|it| it.home().is_some());
            let mut people = Ages::default();
            let mut count = 0.0;
            for group in households.groups() {
                let theirs =
                    at_home().filter(|it| it.home() == Some(group.home) && it.kind == group.kind);
                let mut ages = Ages::default();
                theirs.clone().for_each(|it| ages.add(it.ages()));
                assert_eq!(group.households, theirs.count() as f64);
                assert_eq!(group.people, ages);
                people.add(&ages);
                count += group.households;
            }
            assert_eq!(count, at_home().count() as f64);
            let summary = households.summary();
            assert_eq!(summary.households, count);
            assert_eq!(summary.people, people.count());
            assert_eq!(summary.by_age.child, people.children);
            assert_eq!(summary.people + households.homeless(), households.people());
            let by_cell = households.people_by_cell().into_iter();
            assert_eq!(by_cell.fold(0.0, |sum, it| sum + it.1), summary.people);
            let doing = &summary.by_status;
            let doing = [doing.student, doing.employed, doing.unemployed]
                .into_iter()
                .chain([doing.at_home, doing.retired])
                .sum::<f64>();
            assert_eq!(doing, summary.people);
        }
    }

    #[test]
    fn who_lives_where_is_known_again_after_each_change() {
        let mut households = some();
        assert_eq!(households.people(), 11.0);
        assert_eq!(households.homeless(), 2.0);
        assert_eq!(households.workforce(), 6);
        assert_eq!(households.people_at(3), 8.0);
        assert_eq!(households.living_at(3).count(), 3);
        // One is nine years old, one seventeen, and one not old enough for a school.
        assert_eq!(households.pupils(), BTreeMap::from([(3, 1.0)]));
        assert_eq!(households.teenagers(), BTreeMap::from([(3, 1.0)]));
        let (address, people) = households.displace(3).unwrap();
        assert_eq!((address.cell, people), (3, 8.0));
        assert_eq!(
            (households.people_at(3), households.homeless()),
            (0.0, 10.0)
        );
        assert_eq!(households.displace(3), None);
        assert_eq!(households.send_away(3.0, [3, 1, 4].into_iter()), 6.0);
        assert_eq!(households.people(), 5.0);
        assert!(households.find(1).is_none() && households.find(4).is_some());
    }

    #[test]
    fn a_month_moves_money_only_as_far_as_people_earn_and_pay() {
        let mut households = Households::new(1);
        let renter = home(1, Tenure::Renter);
        let number = households.add_household(Some(renter), &[40]);
        let income = |households: &Households| {
            let means = households.means(Incomes::default()).next().unwrap();
            means.income
        };
        let jobless = income(&households);
        households.hire(&[Some(Job::City)], 50);
        let working = income(&households);
        assert_eq!(jobless, 0.35 * working);
        households.settle_month(50, Incomes::default(), |_| 100.0, |_| false);
        let spare = working * 0.5 - 100.0;
        assert_eq!(households.find(number).unwrap().savings, cents(spare));
        // What they lack comes from what they saved, and then they borrow.
        households.settle_month(100, Incomes::default(), |_| 1e4, |_| false);
        let it = *households.find(number).unwrap();
        assert_eq!(it.savings, 0);
        assert_eq!(it.debt, cents(1e4 - working * 0.5) - cents(spare));
        assert_eq!(households.pay_for_each(|_| 2.0), 2.0);
        assert_eq!(households.find(number).unwrap().debt, it.debt + 200);
    }

    #[test]
    fn people_know_since_when_they_work_or_do_not() {
        let mut households = some();
        let workers = households.workers(|cell| (cell, 0));
        assert_eq!(workers.len(), 6);
        assert_eq!(workers[0].home, Some((3, 0)));
        assert_eq!(workers[2].home, None);
        let mut jobs = vec![None; 6];
        jobs[1] = Some(Job::Firm(4));
        households.hire(&jobs, 100);
        households.hire(&jobs, 150);
        assert_eq!(households.unemployment(200), [(200, 5)]);
        let since: Vec<_> = households
            .workers(|_| (0, 0))
            .iter()
            .map(|it| it.since)
            .collect();
        assert_eq!(since[..2], [0, 100]);
        households.hire(&[None; 6], 170);
        assert_eq!(households.unemployment(200), [(200, 5), (30, 1)]);
    }

    #[test]
    fn households_are_saved_and_loaded_without_a_loss() {
        let grid = Grid {
            width: 10,
            height: 10,
        };
        let mut before = Households::new(3);
        before.arrive(300, 0);
        let place = Address::new(12, 10);
        for (at, household) in before.change().iter_mut().enumerate() {
            household.place = match at % 4 {
                0 => Place::Searching { lost: None },
                1 => Place::Searching {
                    lost: Some((place, at % 8 == 1)),
                },
                _ => Place::Home(place),
            };
        }
        before.money().iter_mut().for_each(|it| it.debt = 77);
        let jobs: Vec<_> = (0..before.workforce())
            .map(|it| [None, Some(Job::City), Some(Job::Firm(it))][it as usize % 3])
            .collect();
        before.hire(&jobs, 40);
        let saved = before.saved(Relocations::default());
        let room = Room {
            renter: 1e4,
            owner: 1e4,
        };
        let load = |saved: &SavedResidents| {
            Households::load(saved, 3, &grid, 50, |_| Some(room), |it| it < 1_000)
        };
        let after = load(&saved).unwrap();
        assert_eq!(after.all(), before.all());
        assert_eq!(after.saved(Relocations::default()), saved);
        let text = serde_json::to_string(&saved).unwrap();
        assert_eq!(
            serde_json::from_str::<SavedResidents>(&text).unwrap(),
            saved
        );

        let breaks: [fn(&mut SavedResidents); 21] = [
            |it| it.next_household = 5,
            |it| it.next_person = 5,
            |it| it.households.swap(0, 1),
            |it| it.households[1].number = it.households[0].number,
            |it| it.households[0].people.clear(),
            |it| it.households[0].savings = -1,
            |it| it.households[0].debt = i64::MAX,
            |it| it.households[2].lost = it.households[1].lost.clone(),
            |it| it.households[2].building_id = Some("building:lot:99,1".into()),
            |it| it.households[0].people[0].0 = it.households[1].people[0].0,
            |it| it.households[0].people[0].1 = 51,
            |it| it.households[0].people[0].1 = -1_000_000,
            |it| it.households[0].people[0].3 = 101,
            |it| it.households[0].people[0].5 = 51,
            |it| it.last_month_tick = 51,
            |it| it.flow = i64::MIN,
            |it| it.events.births = f64::NAN,
            |it| it.households[0].people[0].1 = i64::MIN,
            |it| it.next_household = u32::MAX,
            |it| it.next_person = u32::MAX,
            |it| it.households[0].savings = 1 << 53,
        ];
        for (at, break_it) in breaks.into_iter().enumerate() {
            let mut bad = saved.clone();
            break_it(&mut bad);
            assert_eq!(load(&bad).err(), Some(InvalidHouseholds), "{at}");
        }
        let set_job = |occupation| {
            let mut bad = saved.clone();
            let people = bad.households.iter_mut().flat_map(|it| &mut it.people);
            for person in people {
                person.4 = occupation;
            }
            load(&bad).is_err()
        };
        // No child or pensioner works, and nobody works for a firm that never was.
        assert!(set_job(SavedOccupation::City) && set_job(SavedOccupation::Studies));
        assert!(set_job(SavedOccupation::Firm(1_000)) && !set_job(SavedOccupation::None));
        let full = Households::load(&saved, 3, &grid, 50, |_| None, |_| true);
        assert!(full.is_err());
        let tight = Room {
            renter: 10.0,
            owner: 1e4,
        };
        assert!(Households::load(&saved, 3, &grid, 50, |_| Some(tight), |_| true).is_err());
    }
}
