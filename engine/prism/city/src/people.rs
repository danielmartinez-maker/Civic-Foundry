//! Persons, and the households that they live in.
//!
//! `Households` owns them. Numbers are never used again, so what is said about a number is
//! always about the same person.

use std::ops::{Deref, Range};

use prism_domain::households::HouseholdKind;
pub use prism_domain::people::Education;

use crate::homes::{Address, Band, Home, Taste, Tenure};

pub(crate) const TICKS_PER_YEAR: i64 = 600;
/// No household has more people.
pub const MOST_MEMBERS: usize = 6;

const GROWN_UP: i64 = 18;
/// How old children are, in years, who go to each kind of school.
pub(crate) const ELEMENTARY_SCHOOL: Range<i64> = 6..14;
pub(crate) const HIGH_SCHOOL: Range<i64> = 14..GROWN_UP;
const ADULT: i64 = 25;
const SENIOR: i64 = 65;
/// Nobody who moves to the city is older.
const OLDEST_NEWCOMER: i64 = 94;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Age {
    /// Up to 17 years old.
    Child,
    Youth,
    /// From 25 to 64 years old.
    Adult,
    Senior,
}

impl Age {
    pub(crate) fn of(years: i64) -> Self {
        match years {
            ..GROWN_UP => Self::Child,
            GROWN_UP..ADULT => Self::Youth,
            ADULT..SENIOR => Self::Adult,
            _ => Self::Senior,
        }
    }

    /// The youngest and oldest who move to the city.
    pub(crate) fn years(self) -> (i64, i64) {
        match self {
            Self::Child => (0, GROWN_UP - 1),
            Self::Youth => (GROWN_UP, ADULT - 1),
            Self::Adult => (ADULT, SENIOR - 1),
            Self::Senior => (SENIOR, OLDEST_NEWCOMER),
        }
    }
}

/// Where somebody works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Job {
    /// For the city.
    City,
    /// For the firm with this number.
    Firm(u64),
}

/// Actual modeled high-school instruction observed during enabled months.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SchoolPreparation {
    pub months: u8,
    pub earned: u16,
}

impl SchoolPreparation {
    pub(crate) fn valid(self) -> bool {
        (1..=48).contains(&self.months) && self.earned <= u16::from(self.months) * 1000
    }

    pub(crate) fn credit(&mut self, milli_seats: u16) {
        if self.months < 48 {
            self.months += 1;
            self.earned += milli_seats.min(1000);
        }
    }

    pub fn share(self) -> f64 {
        f64::from(self.earned) / (1000.0 * f64::from(self.months.max(1)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Person {
    pub number: u32,
    /// The tick of birth. Below zero for those born before the city.
    pub birth: i64,
    pub education: Education,
    /// From 0 to 100.
    pub health: u8,
    /// Whether they are at a university.
    pub studies: bool,
    pub job: Option<Job>,
    /// The tick when they began this job, or to look for one.
    pub since: u64,
    pub preparation: Option<SchoolPreparation>,
}

impl Person {
    pub(crate) const NOBODY: Self = Self {
        number: 0,
        birth: 0,
        education: Education::Basic,
        health: 0,
        studies: false,
        job: None,
        since: 0,
        preparation: None,
    };

    /// Full years.
    pub fn years(&self, tick: i64) -> i64 {
        (tick - self.birth).div_euclid(TICKS_PER_YEAR)
    }

    pub fn age(&self, tick: i64) -> Age {
        Age::of(self.years(tick))
    }

    /// Whether they work or look for work.
    pub fn is_worker(&self, tick: i64) -> bool {
        self.could_work(tick) && !self.prefers_home()
    }

    /// Whether they could work, but look after a home or others instead, or are too ill.
    pub fn is_at_home(&self, tick: i64) -> bool {
        self.could_work(tick) && self.prefers_home()
    }

    fn could_work(&self, tick: i64) -> bool {
        !self.studies && matches!(self.age(tick), Age::Youth | Age::Adult)
    }

    fn prefers_home(&self) -> bool {
        draw(0, self.number, AT_HOME) < STAY_AT_HOME
    }

    /// First and last name. They follow from the seed of the city and are not saved.
    pub fn name(&self, seed: u32) -> (&'static str, &'static str) {
        let pick = |purpose| (draw(seed, self.number, purpose) * 16.0) as usize;
        (FIRST_NAMES[pick(FIRST_NAME)], LAST_NAMES[pick(LAST_NAME)])
    }
}

/// The people of a household. The oldest come first.
#[derive(Clone, Copy, Debug)]
pub struct Members {
    count: u8,
    people: [Person; MOST_MEMBERS],
}

impl Default for Members {
    fn default() -> Self {
        Self {
            count: 0,
            people: [Person::NOBODY; MOST_MEMBERS],
        }
    }
}

impl Deref for Members {
    type Target = [Person];

    fn deref(&self) -> &[Person] {
        &self.people[..usize::from(self.count)]
    }
}

impl PartialEq for Members {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl Members {
    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Person> {
        self.people[..usize::from(self.count)].iter_mut()
    }

    pub(crate) fn has_room(&self, more: usize) -> bool {
        self.len() + more <= MOST_MEMBERS
    }

    /// Does nothing if there are too many already.
    pub(crate) fn add(&mut self, person: Person) {
        if self.has_room(1) {
            let at =
                self.partition_point(|it| (it.birth, it.number) < (person.birth, person.number));
            let count = self.len();
            self.people.copy_within(at..count, at + 1);
            self.people[at] = person;
            self.count += 1;
        }
    }

    pub(crate) fn retain(&mut self, stays: impl Fn(&Person) -> bool) {
        let all = *self;
        self.count = 0;
        for person in all.iter().filter(|it| stays(it)) {
            self.people[usize::from(self.count)] = *person;
            self.count += 1;
        }
    }
}

/// How many people of each age, in any number of households.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ages {
    pub children: f64,
    /// From 18 to 24 years old.
    pub youths: f64,
    pub adults: f64,
    /// 65 years old or more.
    pub seniors: f64,
}

impl Ages {
    pub(crate) fn of(members: &[Person], tick: i64) -> Self {
        let mut ages = Self::default();
        for person in members {
            *match person.age(tick) {
                Age::Child => &mut ages.children,
                Age::Youth => &mut ages.youths,
                Age::Adult => &mut ages.adults,
                Age::Senior => &mut ages.seniors,
            } += 1.0;
        }
        ages
    }

    pub fn count(&self) -> f64 {
        self.children + self.youths + self.adults + self.seniors
    }

    pub(crate) fn add(&mut self, other: &Self) {
        self.children += other.children;
        self.youths += other.youths;
        self.adults += other.adults;
        self.seniors += other.seniors;
    }

    /// What people call such a household.
    pub(crate) fn kind(&self) -> HouseholdKind {
        let grown_ups = self.youths + self.adults + self.seniors;
        let is_alone = grown_ups <= 1.0;
        match () {
            () if self.children > 0.0 && is_alone => HouseholdKind::SingleParent,
            () if self.children > 0.0 => HouseholdKind::Family,
            () if self.seniors == grown_ups && is_alone => HouseholdKind::SeniorSingle,
            () if self.seniors == grown_ups => HouseholdKind::SeniorCouple,
            () if !is_alone => HouseholdKind::Couple,
            () if self.youths > 0.0 => HouseholdKind::YoungSingle,
            () => HouseholdKind::Single,
        }
    }
}

/// What a household without a home looks for. Those who lost theirs come first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Home(Address),
    Searching {
        /// The home that they lost, and whether that was because of the rent.
        lost: Option<(Address, bool)>,
    },
}

/// People who live together, and what they own and owe in cents.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Household {
    pub number: u32,
    pub band: Band,
    /// Whether they rent or own their home, or would like to if they have none.
    pub tenure: Tenure,
    pub(crate) place: Place,
    pub savings: i64,
    pub debt: i64,
    pub members: Members,
    /// How old they were in the last month, and what follows from that. Never saved.
    pub(crate) ages: Ages,
    pub kind: HouseholdKind,
}

impl Household {
    pub(crate) fn new(
        number: u32,
        (band, tenure): (Band, Tenure),
        place: Place,
        members: Members,
        tick: i64,
    ) -> Self {
        let ages = Ages::of(&members, tick);
        Self {
            number,
            band,
            tenure,
            place,
            savings: 0,
            debt: 0,
            members,
            ages,
            kind: ages.kind(),
        }
    }

    pub(crate) fn count_ages(&mut self, tick: i64) {
        self.ages = Ages::of(&self.members, tick);
        self.kind = self.ages.kind();
    }

    /// What it looks for in a home more than others.
    pub fn taste(&self) -> Taste {
        Taste::of(self.kind)
    }

    pub fn size(&self) -> f64 {
        self.members.len() as f64
    }

    pub fn home(&self) -> Option<Home> {
        match self.place {
            Place::Home(address) => Some(Home {
                address,
                band: self.band,
                tenure: self.tenure,
            }),
            Place::Searching { .. } => None,
        }
    }

    /// Whether they lost their home because of the rent and have none yet.
    pub(crate) fn is_evicted(&self) -> bool {
        matches!(
            self.place,
            Place::Searching {
                lost: Some((_, true))
            }
        )
    }

    pub fn ages(&self) -> &Ages {
        &self.ages
    }

    /// Those who work or look for work, and those with work.
    pub(crate) fn workers(&self, tick: i64) -> (u32, u32) {
        let workers = self.members.iter().filter(|it| it.is_worker(tick));
        workers.fold((0, 0), |(all, employed), it| {
            (all + 1, employed + u32::from(it.job.is_some()))
        })
    }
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
/// The share of those who could work and do not want to.
const STAY_AT_HOME: f64 = 0.1;

pub(crate) const BIRTH: u32 = 0x50e2_50e2;
const FIRST_NAME: u32 = 0x85eb_ca6b;
const LAST_NAME: u32 = FIRST_NAME ^ 0xa53a_9d3d;
pub(crate) const STUDIES: u32 = 0x27d4_eb2f;
pub(crate) const EDUCATION: u32 = 0x2f1b_60d5;
pub(crate) const HEALTH: u32 = 0x61c3_7a09;
pub(crate) const CAR: u32 = 0x3d9e_1177;
/// Whether they look for work. It is the same in all cities, as it only depends on them.
const AT_HOME: u32 = 0x1b87_3595;
/// How easily they get to work.
pub(crate) const REACH: u32 = 0x7b04_e5c1;

/// A number from 0 to 1 that is always the same for a person and purpose.
pub(crate) fn draw(seed: u32, person: u32, purpose: u32) -> f64 {
    let mut mixed = seed ^ person.wrapping_mul(0x9e37_79b1) ^ purpose;
    mixed ^= mixed >> 16;
    mixed = mixed.wrapping_mul(0x7feb_352d);
    mixed ^= mixed >> 15;
    mixed = mixed.wrapping_mul(0x846c_a68b);
    mixed ^= mixed >> 16;
    let mixed = if mixed == 0 { 0x6d2b_79f5 } else { mixed };
    f64::from(mixed) / 2_f64.powi(32)
}

/// What can happen to people or households in a month.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Event {
    Death = 1,
    Birth,
    Studies,
    School,
    LeaveHome,
    MeetPartner,
    Separate,
    Health,
    Rise,
    Fall,
    Eviction,
    Stress,
    Arrival,
}

/// Whether something with this chance happens to a number at a tick.
pub(crate) fn happens(seed: u32, number: u32, tick: u64, event: Event, chance: f64) -> bool {
    chance > 0.0 && luck(seed, number, tick, event) < chance
}

/// From 0 to 1, for a number, a tick and an event. SplitMix64.
pub(crate) fn luck(seed: u32, number: u32, tick: u64, event: Event) -> f64 {
    let mut mixed = (u64::from(seed) << 32 | u64::from(number))
        ^ (tick << 8 | event as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((mixed ^ (mixed >> 31)) >> 11) as f64 / 2_f64.powi(53)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(number: u32, years: i64) -> Person {
        Person {
            number,
            birth: -years * TICKS_PER_YEAR,
            ..Person::NOBODY
        }
    }

    fn members(years: &[i64]) -> Members {
        let mut members = Members::default();
        for (number, &years) in (1..).zip(years) {
            members.add(person(number, years));
        }
        members
    }

    #[test]
    fn people_grow_older_on_their_birthday() {
        let child = person(1, 17);
        assert_eq!(child.age(599), Age::Child);
        assert_eq!((child.years(600), child.age(600)), (18, Age::Youth));
        assert!(!child.is_worker(599) && child.is_worker(600));
        assert!(!person(1, 65).is_worker(0));
    }

    #[test]
    fn the_oldest_come_first_and_nobody_is_added_to_a_full_household() {
        let mut home = members(&[4, 40, 38]);
        assert_eq!(
            home.iter().map(|it| it.number).collect::<Vec<_>>(),
            [2, 3, 1]
        );
        home.retain(|it| it.number != 3);
        assert_eq!(home.len(), 2);
        let mut full = members(&[1, 2, 3, 4, 5, 6]);
        full.add(person(9, 50));
        assert!(full.len() == MOST_MEMBERS && full.iter().all(|it| it.number != 9));
    }

    #[test]
    fn a_household_is_called_after_who_lives_there() {
        use HouseholdKind::{
            Couple, Family, SeniorCouple, SeniorSingle, Single, SingleParent, YoungSingle,
        };
        for (years, kind) in [
            (vec![20], YoungSingle),
            (vec![30], Single),
            (vec![30, 24], Couple),
            (vec![70, 60], Couple),
            (vec![30, 31, 5], Family),
            (vec![30, 5, 6], SingleParent),
            (vec![70], SeniorSingle),
            (vec![70, 71], SeniorCouple),
        ] {
            assert_eq!(Ages::of(&members(&years), 0).kind(), kind, "{years:?}");
        }
    }

    #[test]
    fn luck_is_even_and_differs_by_event() {
        let lucks: Vec<_> = (0..10_000)
            .map(|number| luck(7, number, 50, Event::Death))
            .collect();
        let mean = lucks.iter().sum::<f64>() / 10_000.0;
        assert!((mean - 0.5).abs() < 0.02, "{mean}");
        let both = (0..10_000).filter(|&it| {
            happens(7, it, 50, Event::Death, 0.1) && happens(7, it, 50, Event::Birth, 0.1)
        });
        assert!((60..150).contains(&both.count()));
    }
}
