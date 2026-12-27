//! Households: who lives together, how they grow, age and die, and what they save.
//!
//! They are counted in groups of the same kind in the same homes, and a group can have a
//! fraction of a household. `Residents` decides how many people live where, and households
//! follow.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use prism_domain::compat::city_save::SavedPeople;
pub use prism_domain::households::HouseholdKind;
use prism_domain::households::{
    LifeEvents, SavedCohort, SavedEvicted, SavedHouseholds, SavedLifeCycle,
};
use prism_domain::js_math::{is_safe_integer, round};
use prism_domain::mobility::SavedMoves;
use prism_world::drainage::Grid;
use serde::Serialize;

use crate::homes::{Address, BANDS, Band, BandProfile, Home, Incomes, Tenure};
use crate::mobility::{Chances, above, below};
use crate::residents::{NOBODY, Residents};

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

/// The people in one household.
pub(crate) struct Members {
    pub children: f64,
    /// From 18 to 24 years old.
    pub youths: f64,
    pub adults: f64,
    /// 65 years old or more.
    pub seniors: f64,
}

pub(crate) const fn members(kind: HouseholdKind) -> &'static Members {
    const fn of(children: f64, youths: f64, adults: f64, seniors: f64) -> Members {
        Members {
            children,
            youths,
            adults,
            seniors,
        }
    }
    match kind {
        HouseholdKind::YoungSingle => &const { of(0.0, 1.0, 0.0, 0.0) },
        HouseholdKind::Single => &const { of(0.0, 0.0, 1.0, 0.0) },
        HouseholdKind::Couple => &const { of(0.0, 0.0, 2.0, 0.0) },
        HouseholdKind::Family => &const { of(FAMILY_CHILDREN, 0.0, 2.0, 0.0) },
        HouseholdKind::SingleParent => &const { of(PARENT_CHILDREN, 0.0, 1.0, 0.0) },
        HouseholdKind::SeniorSingle => &const { of(0.0, 0.0, 0.0, 1.0) },
        HouseholdKind::SeniorCouple => &const { of(0.0, 0.0, 0.0, 2.0) },
    }
}

/// How many people a household has.
pub const fn size(kind: HouseholdKind) -> f64 {
    members(kind).count()
}

const FAMILY_CHILDREN: f64 = 2.0;
const PARENT_CHILDREN: f64 = 1.5;

impl Members {
    pub(crate) const fn count(&self) -> f64 {
        self.children + self.youths + self.adults + self.seniors
    }
}

/// How households of a band live.
struct Habits {
    /// Share of the households that arrive, in the order of `KINDS`.
    mix: [f64; 7],
    /// Share of the youths and older people with basic, secondary and tertiary
    /// education.
    education: [f64; 3],
    /// Share of the income that goes to anything but housing.
    living_costs: f64,
    /// Months of income that a new household has saved.
    saved_months: f64,
    /// Cars for each grown-up, of whom at most two have one.
    cars: f64,
}

const fn habits(band: Band) -> &'static Habits {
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
const MOST_CARS: f64 = 2.0;
/// Share of the youths who study.
pub(crate) const STUDYING_SHARE: f64 = 0.35;
/// Share of the usual income that is left when nobody has work.
const JOBLESS_INCOME: f64 = 0.35;
const PENSION: f64 = 0.6;

const TICKS_PER_MONTH: f64 = 50.0;
const MONTH: f64 = 1.0 / 12.0;
// Each of these is the share of households or people that this happens to in a year.
const COMING_OF_AGE: f64 = 1.0 / 7.0;
const RETIREMENT: f64 = 1.0 / 40.0;
const CHILDREN_LEAVE: f64 = 1.0 / 18.0;
const COUPLE_BIRTHS: f64 = 0.08;
const SINGLE_BIRTHS: f64 = 0.015;
const SENIOR_DEATHS: f64 = 0.04;
const STUDY_YEARS: f64 = 4.0;
/// Share of a new household's savings that children leave home with.
const LEAVING_SAVINGS: f64 = 0.25;

/// More people cannot be born, die or do anything else in a month, or ever.
const MOST_EVENTS_PER_MONTH: f64 = 1e7;
const MOST_EVENTS: f64 = 1e12;
/// Events that lack less than this to a whole one have happened.
const ROUNDING: f64 = 1e-9;
/// How far households may be off the residents in their homes, as a share of these.
const TOLERANCE: f64 = 1e-6;

/// Fewer people than this do not move to another income group in a month.
const FEWEST_MOVING: f64 = 1e-6;

/// At least so many households of a kind lose a home, if there are as many.
const LEAST_EVICTED: f64 = 0.02;

/// What a household that moves to the city has saved, in cents.
fn first_savings(band: Band) -> f64 {
    round(BandProfile::of(band).monthly_income * habits(band).saved_months * 100.0)
}

/// Share of the people of a band who arrive in each kind of household.
pub(crate) fn arriving_shares(band: Band) -> [f64; 7] {
    let mut people = habits(band).mix;
    for (share, kind) in people.iter_mut().zip(KINDS) {
        *share *= members(kind).count();
    }
    let total = people.iter().fold(0.0, |sum, share| sum + share);
    people.map(|share| share / total)
}

/// Homes in the order of the text `building|band|tenure|`, where `|` comes after all
/// digits and `owner` before `renter`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Named {
    /// That text, shortened to what decides the order.
    order: ([u64; 2], Band, Reverse<Tenure>),
    home: Home,
}

impl Named {
    fn of(home: Home) -> Self {
        let mut letters = [0; 16];
        letters[..14].copy_from_slice(&home.address.before_bar());
        let letters = u128::from_be_bytes(letters);
        let letters = [(letters >> 64) as u64, letters as u64];
        Self {
            order: (letters, home.band, Reverse(home.tenure)),
            home,
        }
    }
}

/// Households of one kind in the same homes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cohort {
    households: f64,
    /// Whole cents for each household, as is the debt.
    savings: f64,
    debt: f64,
}

/// How many households of a group would move to another income group in a year.
pub(crate) struct Mover {
    home: Named,
    kind: HouseholdKind,
    pub rising: f64,
    pub falling: f64,
}

/// Saved households that do not fit the residents, or impossible numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidHouseholds;

#[derive(Clone, Debug, PartialEq)]
pub struct Households {
    cohorts: BTreeMap<(Named, HouseholdKind), Cohort>,
    /// What those have who lost their home because of their rent.
    evicted: BTreeMap<Band, SavedEvicted>,
    /// Households that ever moved to the city.
    formed: f64,
    last_settled_tick: i64,
    /// Fractions of a birth and a death that are still to come.
    carried_births: f64,
    carried_deaths: f64,
    events: LifeEvents,
    last_month_tick: i64,
    /// The state of `Residents` that they follow already.
    followed: Option<u64>,
}

impl Default for Households {
    fn default() -> Self {
        Self {
            cohorts: BTreeMap::new(),
            evicted: BTreeMap::new(),
            formed: 0.0,
            last_settled_tick: -1,
            carried_births: 0.0,
            carried_deaths: 0.0,
            events: LifeEvents::default(),
            last_month_tick: -1,
            followed: None,
        }
    }
}

impl Households {
    /// Without saved households, everyone counts as new in the city.
    pub fn load(
        saved: &SavedPeople,
        residents: &Residents,
        grid: &Grid,
        tick: u64,
    ) -> Result<Self, InvalidHouseholds> {
        let mut loaded = Self::default();
        if let Some(saved) = &saved.households {
            loaded.load_cohorts(saved, residents, grid)?;
        } else {
            loaded.follow(residents);
        }
        if let Some(saved) = &saved.life_cycle {
            loaded.load_life_cycle(saved, tick)?;
        }
        Ok(loaded)
    }

    fn load_cohorts(
        &mut self,
        saved: &SavedHouseholds,
        residents: &Residents,
        grid: &Grid,
    ) -> Result<(), InvalidHouseholds> {
        let is_money = |cents: f64| is_safe_integer(cents) && cents >= 0.0;
        let settled = months_until(saved.last_settled_tick).ok_or(InvalidHouseholds)?;
        // Those with low incomes may have had high ones and still have the savings.
        let most_savings = BANDS.iter().fold(0.0, |most, &band| {
            let spare = round(spare_income(band, 1.0) * 100.0);
            f64::max(most, first_savings(band) + (settled + 1.0) * spare)
        });
        for cohort in &saved.cohorts {
            let home = Home {
                address: Address::parse(&cohort.building_id, grid).ok_or(InvalidHouseholds)?,
                band: cohort.band,
                tenure: cohort.tenure,
            };
            let is_valid = residents.housed().contains_key(&home)
                && cohort.households.is_finite()
                && cohort.households > 0.0
                && is_money(cohort.debt)
                && is_money(cohort.savings)
                && cohort.savings <= most_savings;
            let group = Cohort {
                households: cohort.households,
                savings: cohort.savings,
                debt: cohort.debt,
            };
            let before = self.cohorts.insert((Named::of(home), cohort.kind), group);
            if !is_valid || before.is_some() {
                return Err(InvalidHouseholds);
            }
        }
        for (&band, who) in &saved.evicted {
            let is_valid = who.people > 0.0
                && who.people <= residents.evicted(band) + TOLERANCE
                && is_money(who.savings)
                && is_money(who.debt);
            if !is_valid {
                return Err(InvalidHouseholds);
            }
        }
        self.evicted = saved.evicted.clone();
        let is_followed = residents.housed().iter().all(|(home, &residents)| {
            (self.people_in(Named::of(*home)) - residents).abs()
                <= TOLERANCE * f64::max(1.0, residents)
        });
        let formed = saved.formed_households;
        if !is_followed || !formed.is_finite() || formed < 0.0 {
            return Err(InvalidHouseholds);
        }
        self.formed = formed;
        self.last_settled_tick = saved.last_settled_tick;
        Ok(())
    }

    fn load_life_cycle(
        &mut self,
        saved: &SavedLifeCycle,
        tick: u64,
    ) -> Result<(), InvalidHouseholds> {
        let months = months_until(saved.last_month_tick).ok_or(InvalidHouseholds)?;
        let most = f64::min((months + 1.0) * MOST_EVENTS_PER_MONTH, MOST_EVENTS);
        let LifeEvents {
            births,
            deaths,
            graduations,
            came_of_age,
            retirements,
            left_home,
        } = saved.totals;
        let events = [
            births,
            deaths,
            graduations,
            came_of_age,
            retirements,
            left_home,
        ];
        let carried = [saved.carried_births, saved.carried_deaths];
        let is_valid = events.iter().all(|count| (0.0..=most).contains(count))
            && carried.iter().all(|part| (0.0..=1.0).contains(part))
            && saved.last_month_tick <= tick as i64;
        if !is_valid {
            return Err(InvalidHouseholds);
        }
        self.carried_births = saved.carried_births;
        self.carried_deaths = saved.carried_deaths;
        self.events = saved.totals;
        self.last_month_tick = saved.last_month_tick;
        Ok(())
    }

    pub fn saved(&self) -> SavedHouseholds {
        let cohorts = self
            .cohorts
            .iter()
            .map(|((home, kind), cohort)| SavedCohort {
                building_id: home.home.address.building_id(),
                band: home.home.band,
                tenure: home.home.tenure,
                kind: *kind,
                households: cohort.households,
                savings: cohort.savings,
                debt: cohort.debt,
            });
        SavedHouseholds {
            cohorts: cohorts.collect(),
            formed_households: self.formed,
            last_settled_tick: self.last_settled_tick,
            evicted: self.evicted.clone(),
        }
    }

    pub fn saved_life_cycle(&self) -> SavedLifeCycle {
        SavedLifeCycle {
            carried_births: self.carried_births,
            carried_deaths: self.carried_deaths,
            totals: self.events,
            last_month_tick: self.last_month_tick,
        }
    }

    /// How many households of each kind there are where, and the cents that each has saved.
    pub fn savings(&self) -> impl Iterator<Item = (Home, HouseholdKind, f64, f64)> {
        let groups = self.cohorts.iter();
        groups.map(|((home, kind), group)| (home.home, *kind, group.households, group.savings))
    }

    /// How many households of each kind there are where, and the cents that each owes.
    pub(crate) fn debts(&self) -> impl Iterator<Item = (Home, HouseholdKind, f64, f64)> {
        let groups = self.cohorts.iter();
        groups.map(|((home, kind), group)| (home.home, *kind, group.households, group.debt))
    }

    /// Lets nobody owe anything.
    #[cfg(test)]
    pub(crate) fn forgive(&mut self) {
        for group in self.cohorts.values_mut() {
            group.debt = 0.0;
        }
    }

    /// How many households of each kind live where.
    pub(crate) fn groups(&self) -> impl Iterator<Item = (Home, HouseholdKind, f64)> {
        let groups = self.cohorts.iter();
        groups.map(|((home, kind), group)| (home.home, *kind, group.households))
    }

    /// How many households of each kind live in the same homes.
    pub fn living_in(&self, home: Home) -> impl Iterator<Item = (HouseholdKind, f64)> {
        let home = Named::of(home);
        let kinds = (home, HouseholdKind::Couple)..=(home, HouseholdKind::YoungSingle);
        let groups = self.cohorts.range(kinds);
        groups.map(|((_, kind), group)| (*kind, group.households))
    }

    fn weight(&self, home: Named, kind: HouseholdKind) -> f64 {
        let cohort = self.cohorts.get(&(home, kind));
        cohort.map_or(0.0, |cohort| cohort.households)
    }

    fn people_in(&self, home: Named) -> f64 {
        let kinds = (home, HouseholdKind::Couple)..=(home, HouseholdKind::YoungSingle);
        let cohorts = self.cohorts.range(kinds);
        cohorts.fold(0.0, |sum, ((_, kind), cohort)| {
            sum + cohort.households * members(*kind).count()
        })
    }

    /// Makes households move with the residents. New ones come to homes with more
    /// people, and a share of every kind leaves homes with fewer.
    pub fn follow(&mut self, residents: &Residents) {
        if self.followed == Some(residents.revision()) {
            return;
        }
        self.cohorts
            .retain(|(home, _), _| residents.housed().contains_key(&home.home));
        // Those who no longer search found a home or left the city.
        let mut found = self.evicted.clone();
        for (&band, who) in &mut found {
            who.people = f64::max(0.0, who.people - residents.evicted(band));
        }
        let homes = residents.housed().iter();
        let mut homes: Vec<_> = homes
            .map(|(&home, &count)| (Named::of(home), count))
            .collect();
        homes.sort_unstable_by_key(|&(home, _)| home);
        for (home, wanted) in homes {
            let current = self.people_in(home);
            let kinds = KINDS.map(|kind| (home, kind));
            if wanted <= NOBODY {
                for key in kinds {
                    self.cohorts.remove(&key);
                }
            } else if current > wanted + NOBODY {
                let share = wanted / current;
                for key in kinds {
                    if let Some(cohort) = self.cohorts.get_mut(&key) {
                        cohort.households *= share;
                    }
                }
            } else if wanted > current + NOBODY {
                let known = found.entry(home.home.band).or_default();
                self.arrive(home, wanted - current, known);
            }
        }
        for (&band, who) in &mut self.evicted {
            who.people = f64::min(who.people, residents.evicted(band));
        }
        self.evicted.retain(|_, who| who.people > NOBODY);
        self.followed = Some(residents.revision());
    }

    /// Lets people move to homes. Those who are `known` come first, and bring their money.
    fn arrive(&mut self, home: Named, people: f64, known: &mut SavedEvicted) {
        let back = f64::min(known.people, people);
        known.people -= back;
        let known_share = back / people;
        let new = first_savings(home.home.band);
        for (kind, share) in KINDS.into_iter().zip(arriving_shares(home.home.band)) {
            let households = people * share / members(kind).count();
            self.formed += households.max(0.0);
            let size = members(kind).count();
            let mean = |new: f64, known: f64| {
                if known_share > 0.0 {
                    round(new * (1.0 - known_share) + known * size * known_share)
                } else {
                    new
                }
            };
            let arrived = Cohort {
                households,
                savings: mean(new, known.savings),
                debt: mean(0.0, known.debt),
            };
            self.add(home, kind, arrived);
        }
    }

    /// Adds households to a group, which then shares its money equally.
    fn add(&mut self, home: Named, kind: HouseholdKind, new: Cohort) {
        if new.households <= 0.0 {
            return;
        }
        self.cohorts
            .entry((home, kind))
            .and_modify(|cohort| {
                let total = cohort.households + new.households;
                let mean = |old: f64, added: f64| {
                    round((old * cohort.households + added * new.households) / total)
                };
                *cohort = Cohort {
                    households: total,
                    savings: mean(cohort.savings, new.savings),
                    debt: mean(cohort.debt, new.debt),
                };
            })
            .or_insert(new);
    }

    /// Turns households of one kind into others, which keep their money. Returns how
    /// many there were to turn.
    fn turn(
        &mut self,
        home: Named,
        from: HouseholdKind,
        households: f64,
        into: Option<HouseholdKind>,
    ) -> f64 {
        if households <= 0.0 {
            return 0.0;
        }
        let Some(source) = self.cohorts.get_mut(&(home, from)) else {
            return 0.0;
        };
        let moved = Cohort {
            households: f64::min(households, source.households),
            ..*source
        };
        source.households -= moved.households;
        if source.households <= 1e-12 {
            self.cohorts.remove(&(home, from));
        }
        if let Some(into) = into {
            self.add(home, into, moved);
        }
        moved.households
    }

    /// Turns households whose children leave into others. The children live alone, but
    /// in the same homes. Returns how many children left.
    fn empty_nest(
        &mut self,
        home: Named,
        from: HouseholdKind,
        households: f64,
        into: HouseholdKind,
    ) -> f64 {
        let children = self.turn(home, from, households * CHILDREN_LEAVE * MONTH, Some(into))
            * members(from).children;
        let alone = Cohort {
            households: children,
            savings: round(first_savings(home.home.band) * LEAVING_SAVINGS),
            debt: 0.0,
        };
        self.add(home, HouseholdKind::YoungSingle, alone);
        children
    }

    /// Income pays for a home and other things. What is left pays off debts and is
    /// then saved, and what lacks comes from savings and is then borrowed.
    /// `home_cost` is for a month.
    pub fn settle_month(
        &mut self,
        tick: u64,
        employment: f64,
        incomes: Incomes,
        home_cost: impl Fn(Home) -> f64,
    ) {
        for ((Named { home, .. }, kind), cohort) in &mut self.cohorts {
            let share = income_share(*kind, employment, incomes.factor(home.band));
            let cost = f64::max(0.0, home_cost(*home));
            let more =
                incomes.for_children(children_of(*kind)) * (1.0 - habits(home.band).living_costs);
            let left = round((spare_income(home.band, share) + more - cost) * 100.0);
            if left >= 0.0 {
                let repaid = f64::min(cohort.debt, left);
                cohort.debt -= repaid;
                cohort.savings += left - repaid;
            } else {
                let drawn = f64::min(cohort.savings, -left);
                cohort.savings -= drawn;
                cohort.debt += -left - drawn;
            }
        }
        self.last_settled_tick = tick as i64;
    }

    /// Takes a share of the households out of homes for rent if they owe so much, in
    /// dollars, that `is_case` says so. Returns how many people lost which homes.
    /// `Residents` has to follow.
    pub(crate) fn evict(
        &mut self,
        is_case: impl Fn(Home, f64) -> bool,
        share: f64,
    ) -> BTreeMap<Home, f64> {
        let mut lost = BTreeMap::new();
        for ((Named { home, .. }, kind), cohort) in &mut self.cohorts {
            if !is_case(*home, cohort.debt / 100.0) {
                continue;
            }
            let size = members(*kind).count();
            // The last ones do not get fewer and fewer without an end.
            let least = f64::min(cohort.households, LEAST_EVICTED);
            let households = f64::max(cohort.households * share, least);
            cohort.households -= households;
            let people = households * size;
            *lost.entry(*home).or_default() += people;

            let known = self.evicted.entry(home.band).or_default();
            let total = known.people + people;
            let mean =
                |old: f64, each: f64| round((old * known.people + each / size * people) / total);
            *known = SavedEvicted {
                people: total,
                savings: mean(known.savings, cohort.savings),
                debt: mean(known.debt, cohort.debt),
            };
        }
        self.cohorts.retain(|_, cohort| cohort.households > 0.0);
        lost
    }

    /// Households with a home, what they earn in a month if this share of the workforce has
    /// work, and what they saved, both in dollars. In a stable order.
    pub(crate) fn wealth(
        &self,
        employment: f64,
        incomes: Incomes,
    ) -> impl Iterator<Item = (Home, HouseholdKind, f64, f64, f64)> {
        self.cohorts.iter().map(move |((home, kind), cohort)| {
            let usual = BandProfile::of(home.home.band).monthly_income;
            let factor = incomes.factor(home.home.band);
            let income = usual * income_share(*kind, employment, factor)
                + incomes.for_children(children_of(*kind));
            let savings = cohort.savings / 100.0;
            (home.home, *kind, cohort.households, income, savings)
        })
    }

    /// How many households of each group would move to another income group in a year.
    /// Nobody rises in homes that `are_for_low_incomes`.
    pub(crate) fn movers(
        &self,
        chances: &Chances,
        are_for_low_incomes: impl Fn(Home) -> bool,
    ) -> impl Iterator<Item = Mover> {
        self.cohorts
            .iter()
            .filter(|((_, kind), _)| members(*kind).youths + members(*kind).adults > 0.0)
            .map(move |(&(home, kind), cohort)| {
                let is_held = are_for_low_incomes(home.home);
                let band = home.home.band;
                let income = BandProfile::of(band).monthly_income;
                let months = |cents: f64| cents / 100.0 / income;
                let (owed, saved) = (months(cohort.debt), months(cohort.savings));
                Mover {
                    home,
                    kind,
                    rising: if is_held {
                        0.0
                    } else {
                        cohort.households * chances.rising(band, owed)
                    },
                    falling: cohort.households * chances.falling(band, owed, saved),
                }
            })
    }

    /// Lets a month pass in which households move to other income groups, with all they own
    /// and owe. Returns how many did, and how many people that are in which homes and their
    /// new band. `Residents` has to follow.
    pub(crate) fn change_incomes(
        &mut self,
        chances: &Chances,
        are_for_low_incomes: impl Fn(Home) -> bool,
    ) -> (SavedMoves, Vec<(Home, Band, f64)>) {
        // All decide before anyone moves, so that nobody moves twice.
        let movers: Vec<_> = self.movers(chances, are_for_low_incomes).collect();
        let mut moves = SavedMoves::default();
        let mut changes = Vec::new();
        for it in movers {
            let band = it.home.home.band;
            let ways = [
                (it.rising * MONTH, above(band), &mut moves.risen),
                (it.falling * MONTH, below(band), &mut moves.fallen),
            ];
            for (households, new, count) in ways {
                let people = households * size(it.kind);
                if people < FEWEST_MOVING {
                    continue;
                }
                let Some(cohort) = self.cohorts.get_mut(&(it.home, it.kind)) else {
                    continue;
                };
                cohort.households -= households;
                let moving = Cohort {
                    households,
                    ..*cohort
                };
                *count += households;
                changes.push((it.home.home, new, people));
                let home = Home {
                    band: new,
                    ..it.home.home
                };
                self.add(Named::of(home), it.kind, moving);
            }
        }
        (moves, changes)
    }

    /// Lets households pay for water from their savings, at a price for each person in a
    /// cell, and borrow what they lack. Returns what all paid.
    pub(crate) fn pay_for_water(&mut self, price: impl Fn(usize) -> f64) -> f64 {
        let mut cents = 0.0;
        for ((home, kind), cohort) in &mut self.cohorts {
            let due = price(home.home.address.cell) * members(*kind).count();
            let due = round(due * 100.0);
            let drawn = f64::min(cohort.savings, due);
            cohort.savings -= drawn;
            cohort.debt += due - drawn;
            cents += due * cohort.households;
        }
        cents / 100.0
    }

    /// Lets households pay for sewage from their savings, at a price for each person in a
    /// cell, and borrow what they lack. Returns what all paid.
    pub(crate) fn pay_for_sewage(&mut self, price: impl Fn(usize) -> f64) -> f64 {
        self.pay_for_water(price)
    }

    /// How many people live in a building.
    pub fn people_at(&self, cell: usize) -> f64 {
        let here = self.cohorts.iter();
        let here = here.filter(|((home, _), _)| home.home.address.cell == cell);
        here.fold(0.0, |sum, ((_, kind), cohort)| {
            sum + cohort.households * members(*kind).count()
        })
    }

    /// How many people live in each building.
    pub(crate) fn people_by_cell(&self) -> BTreeMap<usize, f64> {
        let mut people = BTreeMap::new();
        for ((home, kind), cohort) in &self.cohorts {
            *people.entry(home.home.address.cell).or_default() +=
                cohort.households * members(*kind).count();
        }
        people
    }

    /// A month in which people are born, grow up, leave home, retire and die. Only
    /// whole people are born and die, counted over the city. `room` tells how many
    /// more residents fit in a building's homes, and `schooling` how many of those who
    /// study can graduate, from 0 to 1. `births_in` tells which share of the usual births
    /// there are in homes. Returns the residents that homes gained or lost.
    pub fn live_month(
        &mut self,
        tick: u64,
        room: impl Fn(Address, Tenure) -> f64,
        schooling: f64,
        births_in: impl Fn(Home) -> f64,
    ) -> Vec<(Home, f64)> {
        let mut homes: Vec<_> = self.cohorts.keys().map(|&(home, _)| home).collect();
        homes.dedup();
        let plans: Vec<_> = homes
            .iter()
            .map(|&home| self.plan(home, births_in(home.home)))
            .collect();
        let total = |amounts: fn(&Plan) -> [f64; 2]| {
            let amounts = plans.iter().flat_map(amounts);
            amounts.fold(0.0, |sum, amount| sum + amount)
        };
        let births = total(Plan::births);
        let deaths = total(Plan::deaths);

        let most_births = 1.0 / (f64::max(COUPLE_BIRTHS, SINGLE_BIRTHS) * MONTH);
        let most_deaths =
            1.0 / (members(HouseholdKind::SeniorCouple).seniors * SENIOR_DEATHS * MONTH);
        let birth_factor = whole_events(self.carried_births, births, most_births);
        let death_factor = whole_events(self.carried_deaths, deaths, most_deaths);
        self.carried_deaths = carry(self.carried_deaths, deaths, death_factor * deaths);

        let (birth_factors, born) = share_births(&homes, &plans, birth_factor, death_factor, room);
        self.carried_births = carry(self.carried_births, births, born);

        let mut changes = Vec::new();
        for ((&home, plan), birth_factor) in homes.iter().zip(&plans).zip(birth_factors) {
            let change = self.live(home, plan, birth_factor, death_factor, schooling);
            if change != 0.0 {
                changes.push((home.home, change));
            }
        }
        self.last_month_tick = tick as i64;
        changes
    }

    /// What is to happen in a home, from who lives there at the start of the month.
    /// What may happen, with this share of the usual births.
    fn plan(&self, home: Named, births: f64) -> Plan {
        let weight = |kind| self.weight(home, kind);
        let couples = weight(HouseholdKind::Couple);
        let singles = weight(HouseholdKind::Single);
        Plan {
            couples,
            singles,
            young: weight(HouseholdKind::YoungSingle),
            families: weight(HouseholdKind::Family),
            single_parents: weight(HouseholdKind::SingleParent),
            new_families: couples * COUPLE_BIRTHS * MONTH * births,
            new_single_parents: singles * SINGLE_BIRTHS * MONTH * births,
            single_deaths: weight(HouseholdKind::SeniorSingle) * SENIOR_DEATHS * MONTH,
            couple_deaths: weight(HouseholdKind::SeniorCouple)
                * members(HouseholdKind::SeniorCouple).seniors
                * SENIOR_DEATHS
                * MONTH,
        }
    }

    /// Lets a month happen in a home. Returns how many residents it gained.
    fn live(
        &mut self,
        home: Named,
        plan: &Plan,
        birth_factor: f64,
        death_factor: f64,
        schooling: f64,
    ) -> f64 {
        use HouseholdKind::{
            Couple, Family, SeniorCouple, SeniorSingle, Single, SingleParent, YoungSingle,
        };
        let new_families = plan.new_families * birth_factor;
        let new_families = self.turn(home, Couple, new_families, Some(Family));
        let new_parents = plan.new_single_parents * birth_factor;
        let new_parents = self.turn(home, Single, new_parents, Some(SingleParent));
        let born = new_families * FAMILY_CHILDREN + new_parents * PARENT_CHILDREN;
        let single_deaths = plan.single_deaths * death_factor;
        let single_deaths = self.turn(home, SeniorSingle, single_deaths, None);
        // The other one lives on alone.
        let couple_deaths = plan.couple_deaths * death_factor;
        let couple_deaths = self.turn(home, SeniorCouple, couple_deaths, Some(SeniorSingle));
        let died = single_deaths + couple_deaths;

        let graduated = plan.young * STUDYING_SHARE * MONTH * schooling / STUDY_YEARS;
        let grown = plan.young * COMING_OF_AGE * MONTH;
        let grown = self.turn(home, YoungSingle, grown, Some(Single));
        let retired = plan.singles * RETIREMENT * MONTH;
        let retired = self.turn(home, Single, retired, Some(SeniorSingle));
        let retired_couples = plan.couples * RETIREMENT * MONTH;
        let retired_couples = self.turn(home, Couple, retired_couples, Some(SeniorCouple));
        let left_families = self.empty_nest(home, Family, plan.families, Couple);
        let left_parents = self.empty_nest(home, SingleParent, plan.single_parents, Single);

        let events = &mut self.events;
        events.births += born;
        events.deaths += died;
        events.graduations += graduated;
        events.came_of_age += grown;
        events.retirements += retired + 2.0 * retired_couples;
        events.left_home += left_families + left_parents;
        born - died
    }

    /// Children who go to elementary school, by cell.
    pub fn pupils(&self) -> BTreeMap<usize, f64> {
        let mut pupils = BTreeMap::new();
        for ((home, kind), cohort) in &self.cohorts {
            let children = cohort.households * members(*kind).children;
            if children > 0.0 {
                *pupils.entry(home.home.address.cell).or_insert(0.0) += children;
            }
        }
        for count in pupils.values_mut() {
            *count = round(*count * 1e9) / 1e9;
        }
        pupils
    }

    /// Everyone in the city. `employment` is the share of the workforce with work.
    pub fn summary(&self, employment: f64) -> PeopleSummary {
        let employment = employment.clamp(0.0, 1.0);
        let mut summary = PeopleSummary {
            life_cycle: self.events,
            ..PeopleSummary::default()
        };
        let mut savings = 0.0;
        let mut debt = 0.0;
        for ((Named { home, .. }, kind), cohort) in &self.cohorts {
            let count = cohort.households;
            let Members {
                children,
                youths,
                adults,
                seniors,
            } = members(*kind);
            let habits = habits(home.band);
            summary.households += count;
            summary.by_type.add(*kind, count);
            let ages = &mut summary.by_age;
            ages.child += count * children;
            ages.youth += count * youths;
            ages.adult += count * adults;
            ages.senior += count * seniors;
            let grown_ups = count * (youths + adults + seniors);
            let education = &mut summary.by_education;
            let [basic, secondary, tertiary] = habits.education;
            education.basic += grown_ups * basic;
            education.secondary += grown_ups * secondary;
            education.tertiary += grown_ups * tertiary;
            let students = count * youths * STUDYING_SHARE;
            let workforce = count * adults + count * youths - students;
            let status = &mut summary.by_status;
            status.student += count * children + students;
            status.retired += count * seniors;
            status.employed += workforce * employment;
            status.unemployed += workforce * (1.0 - employment);
            let drivers = f64::min(MOST_CARS, youths + adults + seniors);
            summary.vehicles += count * drivers * habits.cars;
            savings += count * cohort.savings;
            if cohort.debt > 0.0 {
                summary.households_in_debt += count;
            }
            debt += count * cohort.debt;
        }
        let ages = &summary.by_age;
        summary.people = ages.child + ages.youth + ages.adult + ages.senior;
        summary.labor_force = summary.by_status.employed + summary.by_status.unemployed;
        summary.total_debt = debt / 100.0;
        if summary.households > 0.0 {
            summary.average_household_size = summary.people / summary.households;
            summary.average_savings = savings / summary.households / 100.0;
        }
        summary
    }
}

/// Months that ended up to a tick, of which the first is at tick 0. -1 stands for
/// never.
fn months_until(tick: i64) -> Option<f64> {
    if tick == -1 {
        return Some(0.0);
    }
    let is_tick = tick >= 0 && is_safe_integer(tick as f64);
    is_tick.then(|| (tick as f64 / TICKS_PER_MONTH).floor() + 1.0)
}

/// Children who live in a household and do not work.
pub(crate) fn children_of(kind: HouseholdKind) -> f64 {
    members(kind).children
}

/// What a household earns if this share of the workforce has work, as a share of the
/// usual income of its band. Work brings `factor` times as much as usual.
fn income_share(kind: HouseholdKind, employment: f64, factor: f64) -> f64 {
    let Members { youths, adults, .. } = members(kind);
    if youths + adults == 0.0 {
        PENSION
    } else {
        JOBLESS_INCOME + (1.0 - JOBLESS_INCOME) * employment.clamp(0.0, 1.0) * factor
    }
}

/// What a household with a share of its band's income has for a home.
fn spare_income(band: Band, income_share: f64) -> f64 {
    let income = BandProfile::of(band).monthly_income * income_share;
    income * (1.0 - habits(band).living_costs)
}

/// What may happen in a home in a month. Births and deaths still get a factor.
struct Plan {
    couples: f64,
    singles: f64,
    young: f64,
    families: f64,
    single_parents: f64,
    new_families: f64,
    new_single_parents: f64,
    single_deaths: f64,
    /// Seniors, not couples.
    couple_deaths: f64,
}

impl Plan {
    /// Children of couples and of singles.
    fn births(&self) -> [f64; 2] {
        [
            self.new_families * FAMILY_CHILDREN,
            self.new_single_parents * PARENT_CHILDREN,
        ]
    }

    fn deaths(&self) -> [f64; 2] {
        [self.single_deaths, self.couple_deaths]
    }
}

/// The factor that makes the expected events a whole number, together with what was
/// carried. Zero if there are not enough people for that.
fn whole_events(carried: f64, expected: f64, most: f64) -> f64 {
    if expected <= 0.0 {
        return 0.0;
    }
    let factor = (carried + expected + ROUNDING).floor() / expected;
    if factor > most { 0.0 } else { factor }
}

fn carry(carried: f64, expected: f64, happened: f64) -> f64 {
    (carried + expected - happened).clamp(0.0, 1.0)
}

/// Shares births among homes that have room for them, of which those who die leave
/// some. Returns the factor for each home and how many are born, a whole number.
fn share_births(
    homes: &[Named],
    plans: &[Plan],
    birth_factor: f64,
    death_factor: f64,
    room: impl Fn(Address, Tenure) -> f64,
) -> (Vec<f64>, f64) {
    let sum = |amounts: &[f64]| amounts.iter().fold(0.0, |sum, amount| sum + amount);
    let wanted: Vec<_> = plans
        .iter()
        .map(|plan| {
            let [by_couples, by_singles] = plan.births();
            (by_couples + by_singles) * birth_factor
        })
        .collect();
    // No household has children twice.
    let most = |plan: &Plan, births: f64| {
        if births <= 0.0 {
            return 0.0;
        }
        let mut factor = f64::INFINITY;
        if plan.couples > 0.0 {
            factor = f64::min(factor, 1.0 / (COUPLE_BIRTHS * MONTH * birth_factor));
        }
        if plan.singles > 0.0 {
            factor = f64::min(factor, 1.0 / (SINGLE_BIRTHS * MONTH * birth_factor));
        }
        births * factor
    };
    let most: Vec<_> = plans
        .iter()
        .zip(&wanted)
        .map(|(plan, &births)| most(plan, births))
        .collect();

    // The bands of a building share its room.
    let mut places: BTreeMap<_, Vec<usize>> = BTreeMap::new();
    for (at, Named { home, .. }) in homes.iter().enumerate() {
        let place = (home.address.before_bar(), Reverse(home.tenure));
        places.entry(place).or_default().push(at);
    }
    let places: Vec<_> = places.into_values().collect();
    let of = |place: &[usize], amounts: &[f64]| -> Vec<f64> {
        place.iter().map(|&at| amounts[at]).collect()
    };
    let wanted_by_place: Vec<_> = places.iter().map(|it| sum(&of(it, &wanted))).collect();
    let limits: Vec<_> = places
        .iter()
        .map(|place| {
            let deaths = place.iter().fold(0.0, |sum, &at| {
                let [singles, couples] = plans[at].deaths();
                sum + (singles + couples) * death_factor
            });
            let Home {
                address, tenure, ..
            } = homes[place[0]].home;
            let room = f64::max(0.0, room(address, tenure)) + deaths;
            f64::min(room, sum(&of(place, &most)))
        })
        .collect();
    let possible = wanted_by_place.iter().zip(&limits);
    let possible = possible.fold(
        0.0,
        |sum, (&wanted, limit)| {
            if wanted > 0.0 { sum + limit } else { sum }
        },
    );
    let total = f64::min(sum(&wanted), possible);
    let by_place = share_out(&wanted_by_place, &limits, total);

    let mut births = vec![0.0; homes.len()];
    for (place, total) in places.iter().zip(by_place) {
        let shares = share_out(&of(place, &wanted), &of(place, &most), total);
        for (&at, share) in place.iter().zip(shares) {
            births[at] = share;
        }
    }
    let fitting = sum(&births);
    let whole = (fitting + ROUNDING).floor();
    let scale = if fitting > 0.0 { whole / fitting } else { 0.0 };
    let factors = births.iter().zip(&wanted).map(|(births, &wanted)| {
        if wanted > 0.0 {
            birth_factor * (births / wanted) * scale
        } else {
            0.0
        }
    });
    (factors.collect(), whole)
}

/// Shares a total in proportion to weights, but gives nobody more than their limit.
fn share_out(weights: &[f64], limits: &[f64], total: f64) -> Vec<f64> {
    let mut shares = vec![0.0; weights.len()];
    if total <= 0.0 {
        return shares;
    }
    let mut order: Vec<_> = (0..weights.len()).filter(|&at| weights[at] > 0.0).collect();
    order.sort_by(|&a, &b| {
        let ratio = |at: usize| limits[at] / weights[at];
        ratio(a).total_cmp(&ratio(b))
    });
    let mut remaining = total;
    let mut weight = order.iter().fold(0.0, |sum, &at| sum + weights[at]);
    for (position, &at) in order.iter().enumerate() {
        if weight <= 0.0 {
            break;
        }
        let factor = remaining / weight;
        // Those after this one have more room for their weight.
        if factor * weights[at] <= limits[at] {
            for &at in &order[position..] {
                shares[at] = factor * weights[at];
            }
            break;
        }
        shares[at] = limits[at];
        remaining -= limits[at];
        weight -= weights[at];
    }
    shares
}

/// Everyone in the city, who are not always whole people.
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
pub struct ByStatus {
    pub student: f64,
    pub employed: f64,
    pub unemployed: f64,
    pub retired: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes::BANDS;

    #[test]
    fn everyone_who_arrives_has_a_household() {
        for band in BANDS {
            let total: f64 = arriving_shares(band).iter().sum();
            assert!((total - 1.0).abs() < 1e-12, "{band:?}");
        }
    }

    #[test]
    fn what_does_not_fit_goes_to_others() {
        assert_eq!(share_out(&[1.0, 1.0], &[1.0, 9.0], 6.0), [1.0, 5.0]);
        assert_eq!(share_out(&[1.0, 2.0], &[9.0, 9.0], 6.0), [2.0, 4.0]);
        assert_eq!(share_out(&[0.0, 2.0], &[9.0, 9.0], 6.0), [0.0, 6.0]);
        assert_eq!(share_out(&[1.0], &[9.0], 0.0), [0.0]);
    }

    #[test]
    fn only_whole_people_are_born() {
        assert_eq!(whole_events(0.5, 0.4, 100.0), 0.0);
        assert_eq!(whole_events(0.5, 0.5, 100.0), 2.0);
        // One birth is more than the few people here can have.
        assert_eq!(whole_events(0.999, 0.001, 100.0), 0.0);
        assert_eq!(carry(0.5, 0.5, 1.0), 0.0);
        assert_eq!(carry(0.9, 0.5, 0.0), 1.0);
    }
}
