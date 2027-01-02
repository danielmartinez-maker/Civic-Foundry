//! A month in the lives of the residents: they come and grow up, learn, meet, part, have
//! children, retire and die.
//!
//! What happens to somebody follows from the seed, their number and the tick, so the order
//! in which people are looked at changes nothing.

use std::collections::{BTreeMap, HashMap, HashSet};

use prism_domain::households::HouseholdKind;
use prism_domain::math::pow;

use crate::homes::{Address, BANDS, Band, BandProfile, Home, Tenure};
use crate::household_books::Party;
use crate::households::{
    Households, KINDS, MONTH, MOST_MONEY, STUDYING_SHARE, first_savings, habits,
};
use crate::people::{
    Age, BIRTH, EDUCATION, Education, Event, HEALTH, HIGH_SCHOOL, Household, Members, Person,
    Place, STUDIES, TICKS_PER_YEAR, draw, happens, luck,
};

// Each of these is the chance that it happens to a household or person in a year.
const FIRST_CHILD: f64 = 0.2;
const MORE_CHILDREN: f64 = 0.08;
const SINGLE_BIRTHS: f64 = 0.02;
const LEAVES_HOME: f64 = 0.9;
const MEETS_PARTNER: f64 = 0.06;
const SEPARATES: f64 = 0.02;

/// Nobody older has another child.
const LAST_BIRTH: i64 = 45;
const MOST_CHILDREN: f64 = 3.0;
/// Partners are not further apart in age, in years.
const LARGEST_GAP: i64 = 15;
/// Years at a university.
const STUDY_YEARS: i64 = 4;
/// Children who leave home get the savings divided by this.
const LEAVING_SHARE: i64 = 4;
/// The oldest that anybody gets, in years.
pub(crate) const OLDEST: i64 = 109;

/// Share of the children who finish more than basic school where nobody teaches well, and
/// how many more do where all can learn.
const LEARN_ANYWAY: f64 = 0.35;
const SCHOOLS_TEACH: f64 = 0.55;

/// The most that health changes in a month.
const HEALTH_STEP: f64 = 2.0;
/// So much worse health than usual at an age doubles the risk of death.
const DOUBLES_RISK: f64 = 15.0;

/// For each vacancy and open job, so many people come to an attractive city in a month.
const NEWCOMER_SHARE: f64 = 0.02;

/// How many people want to come to a city in a month that has homes for `free` more.
/// Advertising brings `more` of them, as a share. `luck` is from 0 to 1. With it, the part of a
/// person comes in some months and not in others.
pub(crate) fn newcomers(
    attractiveness: f64,
    free: f64,
    open_jobs: f64,
    more: f64,
    luck: f64,
) -> i64 {
    let drawn = attractiveness.min(1.0) * NEWCOMER_SHARE * (free + open_jobs) * (1.0 + more);
    let least = f64::max(1.0, (2.0 * attractiveness).floor());
    f64::max(least, (drawn + luck).floor()).min(free) as i64
}

/// The chance to die in a year, in usual health.
fn mortality(years: i64) -> f64 {
    match years {
        ..1 => 0.003,
        1..18 => 0.000_2,
        18..40 => 0.000_7,
        40..55 => 0.002,
        55..65 => 0.006,
        65..75 => 0.015,
        75..85 => 0.045,
        85..95 => 0.12,
        _ => 0.3,
    }
}

/// How healthy people of an age are where clinics help everyone.
pub(crate) fn usual_health(years: i64) -> f64 {
    match years {
        ..40 => 92.0,
        40..65 => 85.0,
        65..80 => 70.0,
        _ => 55.0,
    }
}

/// What life is like where people live. Those without a home have it hardest.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Surroundings {
    /// How many of the usual births there are.
    pub births: f64,
    /// How much of the medical help that they need they get, from 0 to 1.
    pub care: f64,
    /// How bad the air is, from 0 to 1.
    pub bad_air: f64,
    /// How bad it is that people who died there wait for a funeral, from 0 to 1.
    pub unburied: f64,
}

const WITHOUT_CARE: f64 = 12.0;
const IN_BAD_AIR: f64 = 10.0;
const WITH_THE_DEAD: f64 = 8.0;
const WITHOUT_HOME: f64 = 20.0;

impl Households {
    /// A household that would come to the city next. It has these numbers until it comes.
    /// Only those with at most `room` people are thought of.
    fn draft(&self, number: u32, first_person: u32, room: usize, tick: u64) -> Household {
        let seed = self.seed;
        let band = band_of(seed, number);
        let wants_to_own = draw(seed, number, NEW_TENURE) < BandProfile::of(band).wants_to_own;
        let tenure = if wants_to_own {
            Tenure::Owner
        } else {
            Tenure::Renter
        };
        let single_parent_children = 1 + usize::from(draw(seed, number, NEW_CHILDREN) < 0.5);
        let people = |kind| match kind {
            HouseholdKind::YoungSingle => (Age::Youth, 1, 0),
            HouseholdKind::Single => (Age::Adult, 1, 0),
            HouseholdKind::Couple => (Age::Adult, 2, 0),
            HouseholdKind::Family => (Age::Adult, 2, 2),
            HouseholdKind::SingleParent => (Age::Adult, 1, single_parent_children),
            HouseholdKind::SeniorSingle => (Age::Senior, 1, 0),
            HouseholdKind::SeniorCouple => (Age::Senior, 2, 0),
        };
        let fits = |kind| {
            let (_, grown_ups, children) = people(kind);
            grown_ups + children <= room
        };
        let kinds = || {
            KINDS
                .into_iter()
                .zip(habits(band).mix)
                .filter(|it| fits(it.0))
        };
        let all = kinds().fold(0.0, |sum, (_, share)| sum + share);
        let mut left = draw(seed, number, NEW_KIND) * all;
        let mut kind = HouseholdKind::YoungSingle;
        for (it, share) in kinds() {
            kind = it;
            left -= share;
            if left < 0.0 {
                break;
            }
        }
        let (age, grown_ups, children) = people(kind);
        let people = (age, grown_ups, children);
        let members = self.family(band, first_person, people, true, tick);
        let place = Place::Searching { lost: None };
        let mut household = Household::new(number, (band, tenure), place, members, self.today());
        household.savings = first_savings(band);
        household
    }

    /// People who live together, with numbers from `first`. Most who `are_new` in the city
    /// and have no children yet are young.
    pub(crate) fn family(
        &self,
        band: Band,
        first: u32,
        (age, grown_ups, children): (Age, usize, usize),
        are_new: bool,
        tick: u64,
    ) -> Members {
        let today = self.today();
        let mut members = Members::default();
        let mut youngest = i64::MAX;
        let grown_ups = std::iter::repeat_n(age, grown_ups);
        let ages = grown_ups.chain(std::iter::repeat_n(Age::Child, children));
        for (number, age) in (first..).zip(ages) {
            let (from, to) = match (age, children) {
                // Parents are not too old for their children.
                (Age::Adult, 1..) => (26, 52),
                (Age::Child, _) => {
                    let (from, to) = age.years();
                    (from, to.min(youngest - 19).max(from))
                }
                _ => age.years(),
            };
            let span = (to - from + 1) * TICKS_PER_YEAR;
            let mut share = draw(self.seed, number, BIRTH);
            if are_new && (age, children) == (Age::Adult, 0) {
                share *= share;
            }
            let lived = from * TICKS_PER_YEAR + (share * span as f64).floor() as i64;
            let years = lived / TICKS_PER_YEAR;
            if age != Age::Child {
                youngest = youngest.min(years);
            }
            let education = match age {
                Age::Child => Education::Basic,
                Age::Youth | Age::Adult | Age::Senior => self.usual_education(band, number),
            };
            let varies = 10.0 * (draw(self.seed, number, HEALTH) - 0.5);
            members.add(Person {
                number,
                birth: today - lived,
                education,
                health: (usual_health(years) + varies) as u8,
                studies: age == Age::Youth && draw(self.seed, number, STUDIES) < STUDYING_SHARE,
                job: None,
                since: tick,
                preparation: None,
            });
        }
        members
    }

    fn usual_education(&self, band: Band, number: u32) -> Education {
        let [basic, secondary, _] = habits(band).education;
        match draw(self.seed, number, EDUCATION) {
            it if it < basic => Education::Basic,
            it if it < basic + secondary => Education::Secondary,
            _ => Education::Tertiary,
        }
    }

    /// How much those earn who come next.
    pub(crate) fn next_band(&self) -> Band {
        band_of(self.seed, self.next_household)
    }

    /// The next household that wants to come, if so many people still may. `room` is the
    /// largest that any home has room for. It gets its home from `welcome`.
    pub(crate) fn next_newcomer(&self, room: usize, tick: u64) -> Option<Household> {
        if self.flow <= 0 || room == 0 {
            return None;
        }
        let household = self.draft(self.next_household, self.next_person, room, tick);
        (household.members.len() as i64 <= self.flow).then_some(household)
    }

    /// Lets a household come that `next_newcomer` told of.
    pub(crate) fn welcome(&mut self, household: Household) {
        let people = household.members.len();
        self.flow -= people as i64;
        self.next_household += 1;
        self.next_person += people as u32;
        self.formed += 1;
        let brought = household.savings - household.debt;
        self.books
            .post(Party::Elsewhere, Party::Households, brought);
        self.add(household);
    }

    /// Lets so many people come who then look for a home.
    pub(crate) fn arrive(&mut self, people: u32, tick: u64) {
        self.are_new = true;
        self.flow = people.into();
        // The last ones are few enough.
        while self.flow > 0 {
            let room = usize::try_from(self.flow).unwrap_or(usize::MAX);
            let household = self.draft(self.next_household, self.next_person, room, tick);
            self.welcome(household);
        }
    }

    /// Lets a month pass. `room` tells how many more residents fit in a building's homes,
    /// and `schooling` how well schools teach those who live in a home, from 0 to 1. `around` tells what life is like
    /// in a home. Returns how many died, by the cell of their home.
    pub(crate) fn live_month(
        &mut self,
        tick: u64,
        room: impl Fn(Address, Tenure) -> f64,
        schooling: impl Fn(Option<Home>) -> f64,
        around: impl Fn(Home) -> Surroundings,
    ) -> BTreeMap<Option<usize>, u32> {
        self.live_month_with_preparation(tick, room, schooling, around, None)
    }

    pub(crate) fn live_month_with_preparation(
        &mut self,
        tick: u64,
        room: impl Fn(Address, Tenure) -> f64,
        schooling: impl Fn(Option<Home>) -> f64,
        around: impl Fn(Home) -> Surroundings,
        preparation: Option<&BTreeMap<usize, u16>>,
    ) -> BTreeMap<Option<usize>, u32> {
        // Months of cities from older saves can be longer or shorter.
        let (before, today) = (self.today(), tick as i64);
        self.last_month_tick = today;
        let seed = self.seed;
        let mut events = self.events;
        let mut deaths = BTreeMap::new();
        let mut orphans = Vec::new();
        // The room that is left where someone was born or moved in.
        let mut left: HashMap<(usize, Tenure), f64> = HashMap::new();
        let mut next_person = self.next_person;

        for household in self.change_all() {
            let surroundings = household.home().map(&around);
            let schooling = schooling(household.home());
            let credit = preparation.map(|by_home| {
                household
                    .home()
                    .and_then(|home| by_home.get(&home.address.cell))
                    .copied()
                    .unwrap_or(0)
            });
            for person in household.members.iter_mut() {
                let learned = if let Some(credit) = credit
                    && HIGH_SCHOOL.contains(&person.years(before))
                {
                    let value = person.preparation.get_or_insert_default();
                    value.credit(credit);
                    value.share()
                } else {
                    schooling
                };
                grow_older(person, seed, before, tick, learned, &mut events);
                if person.preparation.is_some() && !HIGH_SCHOOL.contains(&person.years(today)) {
                    person.preparation = None;
                }
                follow_health(person, seed, tick, surroundings);
            }
            let before = household.members.len();
            household.members.retain(|it| !dies(it, seed, tick));
            let died = (before - household.members.len()) as f64;
            events.deaths += died;
            if died > 0.0 {
                let home = household.home().map(|home| home.address.cell);
                *deaths.entry(home).or_insert(0) += died as u32;
            }
            if let Place::Home(address) = household.place
                && died > 0.0
            {
                let place = (address.cell, household.tenure);
                *left
                    .entry(place)
                    .or_insert_with(|| room(address, household.tenure)) += died;
            }
            household.count_ages(today);
            let ages = household.ages;
            if ages.children > 0.0 && ages.children == ages.count() {
                orphans.push((household.place, household.tenure, household.members));
                household.members = Members::default();
            }
        }
        // Relatives in other towns get what the last of a household had, and their debts.
        let mut left_behind = 0;
        let empty = self.enumerate().filter(|(_, it)| it.members.is_empty());
        let empty: Vec<_> = empty.map(|(at, _)| at).collect();
        for at in empty {
            left_behind += self.remove(at).map_or(0, |it| it.savings - it.debt);
        }

        // Those who get a child, and then those who could. A home without room for a child
        // leaves the birth to someone else in the city.
        let mut parents = Vec::new();
        let mut others = Vec::new();
        for (at, household) in self.enumerate() {
            let births = household.home().map_or(0.0, |home| around(home).births);
            let chance = birth_chance(household, today) * MONTH * births;
            if chance > 0.0 {
                let order = luck(seed, household.number, tick, Event::Birth) / chance;
                let group = if order < 1.0 {
                    &mut parents
                } else {
                    &mut others
                };
                group.push((order, at));
            }
        }
        let mut due = parents.len();
        others.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, at) in parents.into_iter().chain(others) {
            if due == 0 {
                break;
            }
            let Some(household) = self.at(at) else {
                continue;
            };
            let Place::Home(address) = household.place else {
                continue;
            };
            let tenure = household.tenure;
            let place = (address.cell, tenure);
            let room = left.entry(place).or_insert_with(|| room(address, tenure));
            if *room < 1.0 {
                continue;
            }
            *room -= 1.0;
            due -= 1;
            let Some(household) = self.change(at) else {
                continue;
            };
            household.members.add(Person {
                number: next_person,
                birth: today,
                health: usual_health(0) as u8,
                since: tick,
                ..Person::NOBODY
            });
            household.count_ages(today);
            next_person += 1;
            events.births += 1.0;
        }
        self.next_person = next_person;
        self.events = events;
        self.books
            .post(Party::Households, Party::Elsewhere, left_behind);
        self.adopt(orphans, today);
        self.part(tick);
        self.meet(tick, &room, &mut left);
        self.tidy();
        deaths
    }

    /// Lets children who lost their parents live with others in the same homes. Without any,
    /// they go to relatives in other cities.
    fn adopt(&mut self, orphans: Vec<(Place, Tenure, Members)>, today: i64) {
        for (place, tenure, children) in orphans {
            let family = self.enumerate().find(|(_, it)| {
                it.place == place && it.tenure == tenure && it.members.has_room(children.len())
            });
            let family = family.map(|(at, _)| at);
            if let Some(family) = family.and_then(|at| self.change(at)) {
                for child in children.iter() {
                    family.members.add(*child);
                }
                family.count_ages(today);
            }
        }
    }

    /// Lets grown children leave home, and couples separate. All stay in the same building
    /// until they find something better.
    fn part(&mut self, tick: u64) {
        let (seed, today) = (self.seed, self.today());
        let mut next = self.next_household;
        let mut left_home = 0.0;
        let mut new = Vec::new();
        for household in self.change_all() {
            if household.members.len() < 2 {
                continue;
            }
            let oldest = household.members[0];
            let is_child = |it: &Person| it.years(today) + 18 <= oldest.years(today);
            let leaving = household.members.iter().find(|it| {
                let does = Event::LeaveHome;
                it.age(today) != Age::Child
                    && is_child(it)
                    && happens(seed, it.number, tick, does, LEAVES_HOME * MONTH)
            });
            let grown_ups = household.members.iter();
            let grown_ups = grown_ups.filter(|it| it.age(today) != Age::Child && !is_child(it));
            let separates = grown_ups.count() == 2
                && happens(
                    seed,
                    household.number,
                    tick,
                    Event::Separate,
                    SEPARATES * MONTH,
                );
            // The one who goes, and what they take along.
            let (person, savings, debt) = match leaving.copied() {
                Some(person) => {
                    left_home += 1.0;
                    let savings = household.savings / LEAVING_SHARE;
                    household.savings -= savings;
                    (person, savings, 0)
                }
                None if separates => {
                    let (savings, debt) = (household.savings / 2, household.debt / 2);
                    household.savings -= savings;
                    household.debt -= debt;
                    (household.members[1], savings, debt)
                }
                None => continue,
            };
            household.members.retain(|it| it.number != person.number);
            household.count_ages(today);
            let mut members = Members::default();
            members.add(person);
            let who = (household.band, household.tenure);
            new.push(Household {
                savings,
                debt,
                ..Household::new(next, who, household.place, members, today)
            });
            next += 1;
        }
        self.next_household = next;
        self.events.left_home += left_home;
        for household in new {
            self.add(household);
        }
    }

    /// Lets people who live alone or with children meet partners, and move to one of them if
    /// there is room.
    fn meet(
        &mut self,
        tick: u64,
        room: &impl Fn(Address, Tenure) -> f64,
        left: &mut HashMap<(usize, Tenure), f64>,
    ) {
        let (seed, today) = (self.seed, self.today());
        // Those who could, in the order of their birth, by band.
        let mut singles: [Vec<(i64, usize, u32)>; 3] = Default::default();
        for (at, it) in self.enumerate() {
            if it.ages.count() - it.ages.children == 1.0 {
                singles[it.band as usize].push((it.members[0].birth, at, it.number));
            }
        }
        let mut seekers = Vec::new();
        for singles in &mut singles {
            singles.sort_unstable();
            for &(birth, at, number) in &*singles {
                let chance = MEETS_PARTNER * MONTH;
                if !happens(seed, number, tick, Event::MeetPartner, chance) {
                    continue;
                }
                let gap = LARGEST_GAP * TICKS_PER_YEAR;
                let first = singles.partition_point(|it| it.0 < birth - gap);
                let end = singles.partition_point(|it| it.0 <= birth + gap);
                let order = luck(seed, number, tick, Event::Separate);
                let other = singles[first + ((end - first) as f64 * order) as usize].1;
                if other != at {
                    seekers.push((at, other));
                }
            }
        }
        let mut taken = HashSet::new();
        for (one, other) in seekers {
            let (Some(a), Some(b)) = (self.at(one), self.at(other)) else {
                continue;
            };
            let is_free = !taken.contains(&one) && !taken.contains(&other);
            if !is_free || !a.members.has_room(b.members.len()) {
                continue;
            }
            let mut fits = |stays: &Household, comes: &Household| {
                let Place::Home(address) = stays.place else {
                    return false;
                };
                let place = (address.cell, stays.tenure);
                let left = left
                    .entry(place)
                    .or_insert_with(|| room(address, stays.tenure));
                let is_there = (stays.place, stays.tenure) == (comes.place, comes.tenure);
                if !is_there && *left < comes.size() {
                    return false;
                }
                if !is_there {
                    *left -= comes.size();
                }
                true
            };
            let (stays, comes) = if fits(a, b) {
                (one, other)
            } else if fits(b, a) {
                (other, one)
            } else {
                continue;
            };
            taken.extend([one, other]);
            let Some(comes) = self.remove(comes) else {
                continue;
            };
            let Some(stays) = self.change(stays) else {
                continue;
            };
            for person in comes.members.iter() {
                stays.members.add(*person);
            }
            let both = stays.savings - stays.debt + comes.savings - comes.debt;
            stays.savings = MOST_MONEY.min(stays.savings + comes.savings);
            stays.debt = MOST_MONEY.min(stays.debt + comes.debt);
            let lost = both - (stays.savings - stays.debt);
            stays.count_ages(today);
            self.books.post(Party::Households, Party::Elsewhere, lost);
        }
    }
}

fn band_of(seed: u32, household: u32) -> Band {
    let mut left = draw(seed, household, NEW_BAND);
    let mut bands = BANDS.into_iter().filter(|&it| {
        left -= BandProfile::of(it).share;
        left < 0.0
    });
    bands.next().unwrap_or(Band::Upper)
}

const NEW_BAND: u32 = 0x1c69_b3f7;
const NEW_TENURE: u32 = 0x4e67_c6a7;
const NEW_KIND: u32 = 0x58f3_8ded;
const NEW_CHILDREN: u32 = 0x6b43_a9b5;

fn grow_older(
    person: &mut Person,
    seed: u32,
    last: i64,
    tick: u64,
    schooling: f64,
    events: &mut prism_domain::households::LifeEvents,
) {
    let now = tick as i64;
    let (years, before) = (person.years(now), person.years(last));
    if years == before && !person.studies {
        return;
    }
    let is_now = |age: i64| before < age && years >= age;
    if is_now(18) {
        let learns = LEARN_ANYWAY + SCHOOLS_TEACH * schooling.clamp(0.0, 1.0);
        let does = |event, chance| happens(seed, person.number, tick, event, chance);
        if does(Event::School, learns) {
            person.education = person.education.max(Education::Secondary);
            person.studies = does(Event::Studies, STUDYING_SHARE);
            events.graduations += 1.0;
        }
        person.since = tick;
    }
    let is_done = person.studies && (years >= 25 || years >= 18 + STUDY_YEARS && years != before);
    if is_done {
        person.studies = false;
        person.education = Education::Tertiary;
        person.since = tick;
        events.graduations += 1.0;
    }
    events.came_of_age += f64::from(is_now(25));
    if is_now(65) {
        person.since = tick;
        events.retirements += 1.0;
    }
    if !person.is_worker(now) {
        person.job = None;
    }
}

fn follow_health(person: &mut Person, seed: u32, tick: u64, around: Option<Surroundings>) {
    let burden = around.map_or(WITHOUT_HOME + WITHOUT_CARE, |it| {
        WITHOUT_CARE * (1.0 - it.care.clamp(0.0, 1.0))
            + IN_BAD_AIR * it.bad_air.clamp(0.0, 1.0)
            + WITH_THE_DEAD * it.unburied.clamp(0.0, 1.0)
    });
    // Some days are better than others.
    let varies = 6.0 * (luck(seed, person.number, tick, Event::Health) - 0.5);
    let aim = usual_health(person.years(tick as i64)) - burden + varies;
    let step = (aim - f64::from(person.health)).clamp(-HEALTH_STEP, HEALTH_STEP);
    person.health = (f64::from(person.health) + step).round().clamp(0.0, 100.0) as u8;
}

/// The chance to die in a year at an age and with a health from 0 to 100.
pub(crate) fn yearly_risk(years: i64, health: f64) -> f64 {
    let worse = usual_health(years) - health;
    mortality(years) * pow(2.0, worse / DOUBLES_RISK)
}

fn dies(person: &Person, seed: u32, tick: u64) -> bool {
    let years = person.years(tick as i64);
    if years > OLDEST {
        return true;
    }
    let chance = yearly_risk(years, f64::from(person.health)) * MONTH;
    happens(seed, person.number, tick, Event::Death, chance)
}

/// The chance that a household gets a child in a year.
pub(crate) fn birth_chance(household: &Household, today: i64) -> f64 {
    let ages = household.ages;
    let grown_ups = household.members.iter();
    let grown_ups = grown_ups.filter(|it| it.age(today) != Age::Child);
    let years = grown_ups.map(|it| it.years(today));
    // Grown children who still live here do not count.
    let oldest = household.members[0].years(today);
    let parents = years.filter(|years| years + 18 > oldest);
    let (count, youngest) = parents.fold((0, i64::MAX), |(count, youngest), years| {
        (count + 1, youngest.min(years))
    });
    match count {
        _ if youngest > LAST_BIRTH || !household.members.has_room(1) => 0.0,
        _ if ages.children >= MOST_CHILDREN => 0.0,
        1 if ages.children == 0.0 => SINGLE_BIRTHS,
        2 if ages.children == 0.0 => FIRST_CHILD,
        2 if ages.children == 1.0 => 2.0 * MORE_CHILDREN,
        2 => MORE_CHILDREN / 2.0,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::Workers;
    use crate::homes::Address;

    const GOOD: Surroundings = Surroundings {
        births: 1.0,
        care: 1.0,
        bad_air: 0.0,
        unburied: 0.0,
    };

    #[test]
    fn newcomers_arrive_in_proportion_to_vacancies_and_jobs() {
        let usual = |attractiveness, free, jobs| {
            let months = (0..1_000).map(|it| f64::from(it) / 1_000.0);
            let came = months.map(|luck| newcomers(attractiveness, free, jobs, 0.0, luck));
            came.sum::<i64>() as f64 / 1_000.0
        };
        let close = |a: f64, b: f64| assert!((a - b).abs() < 0.01, "{a} {b}");
        let few = usual(1.0, 200.0, 100.0);
        close(few, 300.0 * NEWCOMER_SHARE);
        close(usual(1.0, 400.0, 200.0), 2.0 * few);
        close(
            usual(1.0, 300.0, 100.0) - few,
            usual(1.0, 200.0, 200.0) - few,
        );
        close(usual(0.5, 200.0, 100.0), few / 2.0);
        // A quiet town still grows, but nobody comes without a home.
        assert_eq!(newcomers(0.6, 3.0, 0.0, 0.0, 0.0), 1);
        assert_eq!(newcomers(1.0, 0.0, 5_000.0, 0.3, 0.9), 0);
        assert_eq!(newcomers(1.0, 4.0, 5_000.0, 0.3, 0.9), 4);
    }

    /// So many people who all have a home.
    fn town(people: u32) -> Households {
        let mut households = Households::new(11);
        households.arrive(people, 0);
        for household in households.change_all() {
            let cell = household.number as usize % 50;
            household.place = Place::Home(Address::new(cell, 10));
        }
        households
    }

    fn live(households: &mut Households, months: u64, schooling: f64, around: Surroundings) {
        let start = households.today() as u64;
        for month in 1..=months {
            let tick = start + 50 * month;
            households.live_month(tick, |_, _| 1e6, |_| schooling, |_| around);
        }
    }

    /// Everyone has a number of their own and lives in a household that can be.
    fn check(households: &Households) {
        let today = households.today();
        let mut numbers: Vec<_> = households
            .all()
            .flat_map(|it| it.members.iter().map(|it| it.number))
            .collect();
        let count = numbers.len();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), count);
        assert!(numbers.last().is_none_or(|&it| it < households.next_person));
        assert!(households.all().is_sorted_by(|a, b| a.number < b.number));
        for household in households.all() {
            let ages = household.ages;
            assert_eq!(ages, crate::people::Ages::of(&household.members, today));
            assert!(ages.count() > ages.children, "{household:?}");
        }
    }

    #[test]
    fn newcomers_are_whole_households_of_the_usual_kinds() {
        let households = town(10_000);
        check(&households);
        assert_eq!(households.people(), 10_000.0);
        let summary = households.summary();
        assert!(
            (1.9..2.5).contains(&summary.average_household_size),
            "{summary:?}"
        );
        let children = summary.by_age.child / summary.people;
        assert!((0.15..0.35).contains(&children), "{children}");
        assert!(summary.by_education.tertiary > 0.15 * summary.people);
        for household in households.all() {
            let parent = household.members[0].years(0);
            let mut children = household
                .members
                .iter()
                .filter(|it| it.age(0) == Age::Child);
            assert!(
                children.all(|it| parent - it.years(0) >= 19),
                "{household:?}"
            );
        }
        // The same seed brings the same people.
        assert!(town(10_000).all().eq(households.all()));
    }

    #[test]
    fn children_age_into_school_then_work_then_retirement() {
        let mut households = Households::new(4);
        households.add_household(None, &[40, 17]);
        for _ in 0..400 {
            households.add_household(None, &[64, 17]);
        }
        let child = households.all().next().unwrap().members[1].number;
        let find = |households: &Households| {
            let all = households.all();
            let mut people = all.flat_map(|it| it.members.iter().copied());
            people.find(|it| it.number == child)
        };
        assert!(!find(&households).unwrap().is_worker(0));
        live(&mut households, 12, 1.0, GOOD);
        let grown = find(&households).unwrap();
        assert_eq!(grown.years(600), 18);
        assert!(grown.studies != grown.is_worker(600), "{grown:?}");
        let summary = &households.events;
        assert!(summary.graduations > 300.0 && summary.graduations < 400.0);
        assert!(summary.retirements > 380.0);
        // After four more years, those who studied have a degree and look for work.
        live(&mut households, 60, 1.0, GOOD);
        let all = households.all().flat_map(|it| it.members.iter());
        let young: Vec<_> = all.filter(|it| it.years(3_600) == 23).collect();
        assert!(
            young.len() > 380
                && young
                    .iter()
                    .all(|it| it.is_worker(3_600) != it.is_at_home(3_600))
        );
        let degrees = young
            .iter()
            .filter(|it| it.education == Education::Tertiary);
        let share = degrees.count() as f64 / young.len() as f64;
        assert!((0.2..0.45).contains(&share), "{share}");
        assert!(households.events.left_home > 200.0);
        check(&households);
    }

    /// Cities from older saves had their last month at another tick.
    #[test]
    fn everyone_ages_since_the_last_month_however_long_it_was() {
        let mut households = Households::new(4);
        households.last_month_tick = 500;
        for _ in 0..50 {
            households.add_household(None, &[64, 17]);
        }
        // They have their birthday soon after the last month.
        for household in households.change_all() {
            for person in household.members.iter_mut() {
                person.birth -= TICKS_PER_YEAR - 10;
                if person.years(500) == 64 {
                    person.job = Some(crate::people::Job::City);
                }
            }
        }
        live_until(&mut households, 580);
        let all = |households: &Households| -> Vec<Person> {
            let all = households.all();
            all.flat_map(|it| it.members.iter().copied()).collect()
        };
        let retired = households.events.retirements;
        assert!(retired > 40.0);
        assert!(all(&households).iter().all(|it| it.job.is_none()));
        // The next month is short, and nobody grows up twice.
        let graduated = households.events.graduations;
        live_until(&mut households, 590);
        assert_eq!(households.events.graduations, graduated);
        assert_eq!(households.events.retirements, retired);
        // Those who grow old in a very long month stop working too.
        for household in households.change_all() {
            for person in household.members.iter_mut() {
                person.studies = false;
                person.job = person.is_worker(590).then_some(crate::people::Job::City);
            }
        }
        live_until(&mut households, 590 + 50 * TICKS_PER_YEAR as u64);
        let now = households.today();
        let mut workers = all(&households).into_iter().filter(|it| it.job.is_some());
        assert!(workers.all(|it| it.is_worker(now)));
    }

    fn live_until(households: &mut Households, tick: u64) {
        households.live_month(tick, |_, _| 100.0, |_| 1.0, |_| GOOD);
    }

    #[test]
    fn mortality_applies_at_all_ages_by_health() {
        // Everyone can die, and nobody lives forever.
        assert!((0..=OLDEST).all(|years| mortality(years) > 0.0));
        let died = |years: i64, health: u8| {
            let person = |number| Person {
                number,
                birth: -years * TICKS_PER_YEAR,
                health,
                ..Person::NOBODY
            };
            (0..200_000).filter(|&it| dies(&person(it), 3, 0)).count()
        };
        for (years, health) in [(10, 92), (30, 92), (50, 85), (70, 70), (85, 55)] {
            let usual = died(years, health);
            assert!(usual > 0, "{years}");
            assert!(died(years, health - 45) > 4 * usual, "{years}");
        }
        assert!(died(85, 55) > died(70, 70) && died(70, 70) > died(50, 85));
        assert_eq!(died(OLDEST + 1, 100), 200_000);

        let after = |around| {
            let mut households = town(4_000);
            live(&mut households, 60, 1.0, around);
            let summary = households.summary();
            (households.events.deaths, summary.average_health)
        };
        let bad = Surroundings {
            care: 0.0,
            bad_air: 1.0,
            unburied: 0.0,
            ..GOOD
        };
        let (good, bad) = (after(GOOD), after(bad));
        assert!(
            bad.0 > 1.3 * good.0 && bad.1 < good.1 - 15.0,
            "{good:?} {bad:?}"
        );
    }

    #[test]
    fn households_form_and_dissolve() {
        let mut households = town(4_000);
        let start = households.next_household;
        let (mut savings, mut met, mut parted) = (households.wealth(), 0, 0);
        for _ in 0..36 {
            let before: Vec<_> = households.all().map(|it| it.number).collect();
            let next = households.next_household;
            live(&mut households, 1, 1.0, GOOD);
            check(&households);
            met += before
                .iter()
                .filter(|&&it| households.find(it).is_none())
                .count();
            parted += households.next_household - next;
            // They share what they have. Only what the dead leave behind is gone.
            assert!(households.wealth() <= savings);
            savings = households.wealth();
        }
        assert!(met > 100 && parted > 50, "{met} {parted}");
        assert!(households.next_household > start && households.events.left_home > 20.0);
    }

    #[test]
    fn nobody_is_born_or_moves_together_where_there_is_no_room() {
        let mut households = town(3_000);
        let people = |households: &Households| households.people_by_cell().clone();
        for month in 1..=24 {
            let before = people(&households);
            households.live_month(50 * month, |_, _| 0.0, |_| 1.0, |_| GOOD);
            for (cell, count) in people(&households) {
                assert!(count <= before[&cell]);
            }
        }
        // Those who die leave room for others.
        assert!(households.events.births > 0.0);
        assert!(households.events.births <= households.events.deaths);
    }

    #[test]
    fn everyone_is_counted_when_they_are_born_or_die() {
        let mut households = town(3_000);
        live(&mut households, 24, 0.5, GOOD);
        let events = households.events;
        // Children without parents go to relatives if nobody here takes them.
        let expected = 3_000.0 + events.births - events.deaths;
        assert!(households.people() <= expected && households.people() > expected - 20.0);
        assert!(events.births > 20.0 && events.deaths > 20.0, "{events:?}");
    }

    #[test]
    fn education_distribution_responds_to_schooling_quality() {
        let learned = |schooling| {
            let mut households = town(6_000);
            live(&mut households, 120, schooling, GOOD);
            let today = households.today();
            let all = households.all().flat_map(|it| it.members.iter());
            let young: Vec<_> = all
                .filter(|it| (18..28).contains(&it.years(today)))
                .collect();
            let who = young.iter().filter(|it| it.education != Education::Basic);
            who.count() as f64 / young.len() as f64
        };
        let (bad, good) = (learned(0.0), learned(1.0));
        assert!(good > bad + 0.2, "{bad} {good}");
    }

    #[test]
    fn those_with_a_school_nearby_finish_it_more_often() {
        let mut households = town(6_000);
        let teaches = |home: Option<Home>| {
            let is_even = home.is_some_and(|it| it.address.cell.is_multiple_of(2));
            if is_even { 1.0 } else { 0.0 }
        };
        // The first who come of age learned where they live now.
        for month in 1..=12 {
            households.live_month(50 * month, |_, _| 0.0, teaches, |_| GOOD);
        }
        let today = households.today();
        let finished = |even: bool| {
            let homes = households.at_home();
            let homes = homes.filter(|it| it.0.address.cell.is_multiple_of(2) == even);
            let people = homes.flat_map(|it| it.1.members.iter());
            let young: Vec<_> = people.filter(|it| it.years(today) == 18).collect();
            assert!(young.len() > 10);
            let done = young.iter().filter(|it| it.education != Education::Basic);
            done.count() as f64 / young.len() as f64
        };
        let (near, far) = (finished(true), finished(false));
        assert!(near > far + 0.2, "{near} {far}");
    }

    #[test]
    fn measured_preparation_changes_the_existing_school_graduation() {
        let mut high = town(6_000);
        let mut low = high.clone();
        let credits = (0..50).map(|cell| (cell, 1000)).collect();
        let none = BTreeMap::new();
        for month in 1..=12 {
            high.live_month_with_preparation(
                50 * month,
                |_, _| 0.0,
                |_| 0.5,
                |_| GOOD,
                Some(&credits),
            );
            low.live_month_with_preparation(50 * month, |_, _| 0.0, |_| 0.5, |_| GOOD, Some(&none));
        }
        let count = |households: &Households| {
            let today = households.today();
            let people = households.all().flat_map(|it| it.members.iter());
            let grown: Vec<_> = people.filter(|it| it.years(today) == 18).collect();
            assert!(grown.len() > 20);
            assert!(grown.iter().all(|it| it.preparation.is_none()));
            grown
                .iter()
                .filter(|it| it.education != Education::Basic)
                .count()
        };
        assert!(count(&high) > count(&low) + 10);
    }

    #[test]
    fn the_same_month_is_the_same_for_a_copy() {
        let mut one = town(1_000);
        let mut other = one.clone();
        live(&mut one, 30, 0.7, GOOD);
        live(&mut other, 30, 0.7, GOOD);
        assert!(one.all().eq(other.all()));
        assert_eq!(one.events, other.events);
    }

    /// `cargo test --release -p prism-city people_benchmark -- --ignored --nocapture`
    #[test]
    #[ignore = "manual wall-clock benchmark"]
    fn people_benchmark() {
        use std::time::Instant;
        for count in [10_000, 100_000, 250_000] {
            let mut households = Households::new(11);
            let time = |name: &str, times: u32, work: &mut dyn FnMut()| {
                let start = Instant::now();
                (0..times).for_each(|_| work());
                let each = start.elapsed() / times;
                eprintln!("{count:>7} people  {name:<20} {each:>10.1?}");
            };
            time("arrive", 1, &mut || households.arrive(count, 0));
            for household in households.change_all() {
                let cell = household.number as usize / 8;
                household.place = Place::Home(Address::new(cell, 1_000));
            }
            let mut month = 0;
            time("a month of life", 20, &mut || {
                month += 1;
                households.live_month(50 * month, |_, _| 10.0, |_| 0.8, |_| GOOD);
            });
            let incomes = crate::homes::Incomes::default();
            time("a month of money", 20, &mut || {
                households.settle_month(
                    &Workers::default(),
                    50 * month,
                    incomes,
                    |_| 700.0,
                    |_| false,
                );
            });
            time("who lives where", 20, &mut || {
                assert!(households.change_all().count() > 0);
                assert!(households.people() > 0.0);
            });
            time("summary", 20, &mut || {
                assert!(households.summary().people > 0.0)
            });
            time("workers", 20, &mut || {
                assert!(
                    !households
                        .workers(|cell| (cell, 0), &Workers::default())
                        .is_empty()
                );
            });
            let mut size = 0;
            time("save", 3, &mut || {
                let saved = households.saved(Default::default());
                size = serde_json::to_string(&saved).expect("JSON").len();
            });
            eprintln!(
                "{count:>7} people  {size} bytes, {} left",
                households.people()
            );
        }
    }
}
