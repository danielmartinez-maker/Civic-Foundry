//! Makes persons out of the counts of older saves.
//!
//! Until format 1, a city counted people in fractions, by home and kind of household. Here
//! everyone gets a number. The city keeps as many people as it had, each home as many as
//! before give or take one, and all money.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use prism_domain::compat::city_save::SavedCounts;
use prism_domain::economy::SavedUnemployment;
use prism_domain::households::{SavedHouseholds, SavedHousing, SavedLifeCycle};
use prism_domain::js_math::{is_safe_integer, round};
use prism_world::drainage::Grid;

use crate::homes::{Address, BANDS, Band, Home, Room, Tenure};
use crate::household_books::Books;
use crate::households::{
    HouseholdKind, Households, KINDS, MOST_MONEY, arriving_shares, can_have_happened,
    first_savings, months_until, usual_members,
};
use crate::people::{Age, Household, MOST_MEMBERS, Place};

/// Fewer residents than this were nobody.
const NOBODY: f64 = 1e-9;
const TOTAL_TOLERANCE: f64 = 1e-6;
/// How far households could be off the residents in their homes, as a share of these.
const TOLERANCE: f64 = 1e-6;
/// Without homes to limit them, a small file could ask for more people than memory holds.
const MOST_WITHOUT_HOME: f64 = 1e6;
/// Nobody could save more in a month, in cents.
const MOST_SAVED: f64 = 1e6;
/// Longer unemployment counted as this long, in ticks.
const LONGEST_UNEMPLOYMENT: u64 = 1200;

/// Saved residents who live where nobody can, or do not fit there, or are not as many as the
/// city has, or whose households are not they.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InvalidPeople;

/// Households of one kind that lived in the same homes. Money is in cents for each.
#[derive(Clone, Copy, Debug)]
struct Cohort {
    kind: HouseholdKind,
    households: f64,
    savings: f64,
    debt: f64,
}

impl Cohort {
    fn people(&self) -> f64 {
        self.households * usual_members(self.kind).count()
    }
}

#[derive(Debug)]
struct Homeless {
    band: Band,
    wanted: Tenure,
    lost: Option<(Address, bool)>,
    residents: f64,
}

/// `room_at` tells how many residents a building in use has room for, if it is residential.
pub(crate) fn settle(
    saved: &SavedCounts,
    seed: u32,
    grid: &Grid,
    tick: u64,
    room_at: impl Fn(usize) -> Option<Room>,
) -> Result<Households, InvalidPeople> {
    let population = saved.population.floor();
    if !is_safe_integer(population) || !(0.0..=1e8).contains(&population) {
        return Err(InvalidPeople);
    }
    let mut people = Households::new(seed);
    if let Some(saved) = &saved.life_cycle {
        read_life_cycle(&mut people, saved, tick)?;
    }
    if people.last_month_tick < 0 {
        // Everyone is as old now as those who come.
        people.last_month_tick = tick as i64;
    }
    let Some(housing) = &saved.housing else {
        if population > MOST_WITHOUT_HOME {
            return Err(InvalidPeople);
        }
        people.arrive(population as u32, tick);
        return Ok(people);
    };
    let housed = read_housed(housing, grid, room_at)?;
    let homeless = read_homeless(housing, grid)?;
    if homeless.iter().fold(0.0, |sum, it| sum + it.residents) > MOST_WITHOUT_HOME {
        return Err(InvalidPeople);
    }
    let all = housed.iter().map(|(_, (residents, _))| residents);
    let all = all.chain(homeless.iter().map(|it| &it.residents));
    if (all.fold(0.0, |sum, it| sum + it) - population).abs() > TOTAL_TOLERANCE {
        return Err(InvalidPeople);
    }
    let cohorts = match &saved.households {
        Some(saved) => read_cohorts(saved, &housed, grid, tick)?,
        None => BTreeMap::new(),
    };
    let mut evicted = [None; 3];
    if let Some(saved) = &saved.households {
        people.formed = saved.formed_households.ceil() as u64;
        people.last_settled_tick = saved.last_settled_tick;
        for (&band, who) in &saved.evicted {
            let there = homeless.iter().filter(|it| it.band == band);
            let there = there.filter(|it| it.lost.is_some_and(|(_, evicted)| evicted));
            let there = there.fold(0.0, |sum, it| sum + it.residents);
            let is_valid = who.people > 0.0
                && who.people <= there + TOLERANCE
                && is_money(who.savings)
                && is_money(who.debt);
            if !is_valid {
                return Err(InvalidPeople);
            }
            // For each resident who was evicted.
            let share = if there > 0.0 { who.people / there } else { 0.0 };
            evicted[band as usize] = Some([who.savings * share, who.debt * share]);
        }
    }

    // Shares that add up to the whole city, so that no rounding is lost.
    let mut groups: Vec<_> = housed
        .iter()
        .map(|(home, it)| (order(home), it.0))
        .collect();
    groups.sort_by_key(|&(order, _)| order);
    let mut shares: Vec<_> = groups.iter().map(|&(_, residents)| residents).collect();
    shares.extend(homeless.iter().map(|it| it.residents));
    let whole = whole_shares(&shares, population as u64);
    let (at_home, without) = whole.split_at(groups.len());
    let mut counts: Vec<_> = groups
        .iter()
        .zip(at_home)
        .map(|(((.., home), _), &people)| (home.0, people))
        .collect();
    // Numbers count through the homes in their own order.
    counts.sort_by_key(|&(home, _)| home);

    let mut settlers = Settlers {
        people,
        tick,
        // Money of groups that are too small for anybody goes to the next.
        purse: [0.0; 2],
    };
    let mut left: BTreeMap<(Address, Tenure), f64> = BTreeMap::new();
    for (home, count) in counts {
        let usual;
        let cohorts = match cohorts.get(&home) {
            Some(cohorts) => cohorts,
            None => {
                usual = usual_cohorts(home.band, count as f64);
                &usual
            }
        };
        let (_, room) = housed[&home];
        let left = left.entry((home.address, home.tenure)).or_insert(room);
        settlers.move_in(home, count, cohorts, left);
    }
    for (who, &count) in homeless.iter().zip(without) {
        let is_evicted = who.lost.is_some_and(|(_, evicted)| evicted);
        let known = evicted[who.band as usize].filter(|_| is_evicted);
        settlers.lose_home(who, count, known);
    }
    Ok(settlers.done())
}

/// The order in which older games rounded: `building|band|tenure`, where `|` comes after all
/// digits and `owner` before `renter`.
type Order = ([u8; 14], Band, Reverse<Tenure>, Wrapped);

/// Never decides an order, as only one home has all of the rest.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Wrapped(Home);

fn order(home: &Home) -> Order {
    let place = home.address.before_bar();
    (place, home.band, Reverse(home.tenure), Wrapped(*home))
}

fn is_money(cents: f64) -> bool {
    is_safe_integer(cents) && cents >= 0.0
}

fn is_amount(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

/// The residents of each home, and how many its building has room for.
type Housed = BTreeMap<Home, (f64, f64)>;

fn read_housed(
    saved: &SavedHousing,
    grid: &Grid,
    room_at: impl Fn(usize) -> Option<Room>,
) -> Result<Housed, InvalidPeople> {
    let mut housed = Housed::new();
    let mut taken: BTreeMap<(Address, Tenure), f64> = BTreeMap::new();
    for it in &saved.allocations {
        let address = Address::parse(&it.building_id, grid).ok_or(InvalidPeople)?;
        let home = Home {
            address,
            band: it.band,
            tenure: it.tenure,
        };
        let room = room_at(address.cell).ok_or(InvalidPeople)?;
        let room = room.of_tenure(it.tenure);
        let is_new = housed.insert(home, (it.residents, room)).is_none();
        let taken = taken.entry((address, it.tenure)).or_default();
        *taken += it.residents;
        // Homes had room for fractions of people.
        if !is_new || !is_amount(it.residents) || *taken > room + 0.5 + NOBODY {
            return Err(InvalidPeople);
        }
    }
    Ok(housed)
}

fn read_homeless(saved: &SavedHousing, grid: &Grid) -> Result<Vec<Homeless>, InvalidPeople> {
    let homeless = saved.unplaced.iter().map(|it| {
        let from = it.displaced_from_building_id.as_ref();
        let from = from
            .map(|name| Address::parse(name, grid).ok_or(InvalidPeople))
            .transpose()?;
        let is_valid = is_amount(it.residents) && it.displaced >= it.evicted;
        match (from, it.displaced) {
            (None, true) => Err(InvalidPeople),
            _ if !is_valid => Err(InvalidPeople),
            (from, displaced) => Ok(Homeless {
                band: it.band,
                wanted: it.tenure_preference,
                lost: from
                    .filter(|_| displaced)
                    .map(|it_was| (it_was, it.evicted)),
                residents: it.residents,
            }),
        }
    });
    homeless.collect()
}

fn read_cohorts(
    saved: &SavedHouseholds,
    housed: &Housed,
    grid: &Grid,
    tick: u64,
) -> Result<BTreeMap<Home, Vec<Cohort>>, InvalidPeople> {
    let settled = months_until(saved.last_settled_tick).ok_or(InvalidPeople)?;
    // Those with low incomes may have had high ones and still have the savings.
    let most_savings = BANDS.iter().fold(0.0, |most, &band| {
        f64::max(
            most,
            first_savings(band) as f64 + (settled + 1.0) * MOST_SAVED,
        )
    });
    let mut cohorts: BTreeMap<Home, Vec<Cohort>> = BTreeMap::new();
    for it in &saved.cohorts {
        let home = Home {
            address: Address::parse(&it.building_id, grid).ok_or(InvalidPeople)?,
            band: it.band,
            tenure: it.tenure,
        };
        let is_valid = housed.contains_key(&home)
            && it.households.is_finite()
            && it.households > 0.0
            && is_money(it.debt)
            && is_money(it.savings)
            && it.savings <= most_savings;
        let here = cohorts.entry(home).or_default();
        if !is_valid || here.iter().any(|other| other.kind == it.kind) {
            return Err(InvalidPeople);
        }
        here.push(Cohort {
            kind: it.kind,
            households: it.households,
            savings: it.savings,
            debt: it.debt,
        });
    }
    let is_followed = housed.iter().all(|(home, &(residents, _))| {
        let here = cohorts.get(home).into_iter().flatten();
        let people = here.fold(0.0, |sum, it| sum + it.people());
        (people - residents).abs() <= TOLERANCE * f64::max(1.0, residents)
    });
    let formed = saved.formed_households;
    if !is_followed || !is_amount(formed) || saved.last_settled_tick > tick as i64 {
        return Err(InvalidPeople);
    }
    for here in cohorts.values_mut() {
        here.sort_by_key(|it| KINDS.iter().position(|kind| *kind == it.kind));
    }
    Ok(cohorts)
}

fn read_life_cycle(
    people: &mut Households,
    saved: &SavedLifeCycle,
    tick: u64,
) -> Result<(), InvalidPeople> {
    let mut events = saved.totals;
    let is_valid = [saved.carried_births, saved.carried_deaths]
        .iter()
        .all(|part| (0.0..=1.0).contains(part))
        && saved.last_month_tick <= tick as i64
        && can_have_happened(&events, saved.last_month_tick);
    for count in [
        &mut events.births,
        &mut events.deaths,
        &mut events.graduations,
        &mut events.came_of_age,
        &mut events.retirements,
        &mut events.left_home,
    ] {
        *count = round(*count);
    }
    people.events = events;
    people.last_month_tick = saved.last_month_tick;
    is_valid.then_some(()).ok_or(InvalidPeople)
}

/// What homes of so many people had before saves counted households.
fn usual_cohorts(band: Band, people: f64) -> Vec<Cohort> {
    let cohorts = KINDS.into_iter().zip(arriving_shares(band));
    let cohorts = cohorts.map(|(kind, share)| Cohort {
        kind,
        households: people * share / usual_members(kind).count(),
        savings: first_savings(band) as f64,
        debt: 0.0,
    });
    cohorts.collect()
}

/// Makes whole numbers of these that add up to `total`. Those that lose most when rounded
/// down get the rest, the first of equal ones first.
fn whole_shares(shares: &[f64], total: u64) -> Vec<u64> {
    const QUANTUM: f64 = 1e6;
    if shares.is_empty() {
        return Vec::new();
    }
    let parts = shares.iter().map(|share| (share * QUANTUM).round() as u64);
    let parts: Vec<_> = parts.collect();
    let mut whole: Vec<_> = parts.iter().map(|part| part / QUANTUM as u64).collect();
    let mut sum: u64 = whole.iter().sum();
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

struct Settlers {
    people: Households,
    tick: u64,
    /// Savings and debts in cents that are still without an owner, with parts of cents, so
    /// that rounding loses nothing.
    purse: [f64; 2],
}

impl Settlers {
    /// Takes the share of the next of so many households out of the purse.
    fn pay_out(&mut self, households: usize) -> [i64; 2] {
        self.purse.each_mut().map(|purse| {
            let share = (*purse / households as f64).floor();
            *purse -= share;
            share as i64
        })
    }

    fn move_in(&mut self, home: Home, count: u64, cohorts: &[Cohort], left: &mut f64) {
        let shares: Vec<_> = cohorts.iter().map(Cohort::people).collect();
        for (cohort, people) in cohorts.iter().zip(whole_shares(&shares, count)) {
            self.purse[0] += cohort.savings * cohort.households;
            self.purse[1] += cohort.debt * cohort.households;
            let homes = split(cohort.kind, people);
            for (at, &(grown_ups, children)) in homes.iter().enumerate() {
                let size = (grown_ups + children) as f64;
                // Where rounding made too many, the last look for another home.
                let place = if *left >= size {
                    *left -= size;
                    Place::Home(home.address)
                } else {
                    Place::Searching { lost: None }
                };
                let money = self.pay_out(homes.len() - at);
                let who = (home.band, home.tenure);
                self.add(who, place, cohort.kind, (grown_ups, children), money);
            }
        }
    }

    /// `known` is what each of them has saved and owes, if they were evicted.
    fn lose_home(&mut self, who: &Homeless, count: u64, known: Option<[f64; 2]>) {
        let mut left = count as f64;
        let mut money = known.unwrap_or_default().map(|it| it * who.residents);
        if count == 0 {
            for (purse, money) in self.purse.iter_mut().zip(money) {
                *purse += money;
            }
        }
        let shares = arriving_shares(who.band).map(|share| share * count as f64);
        for (kind, people) in KINDS.into_iter().zip(whole_shares(&shares, count)) {
            for (grown_ups, children) in split(kind, people) {
                let size = (grown_ups + children) as f64;
                let money = match known {
                    Some(_) => {
                        for (purse, money) in self.purse.iter_mut().zip(&mut money) {
                            let share = *money * size / left;
                            *money -= share;
                            *purse += share;
                        }
                        left -= size;
                        self.pay_out(1)
                    }
                    None => [first_savings(who.band), 0],
                };
                let place = Place::Searching { lost: who.lost };
                let band = (who.band, who.wanted);
                self.add(band, place, kind, (grown_ups, children), money);
            }
        }
    }

    fn add(
        &mut self,
        who: (Band, Tenure),
        place: Place,
        kind: HouseholdKind,
        (grown_ups, children): (usize, usize),
        [savings, debt]: [i64; 2],
    ) {
        let age = match kind {
            HouseholdKind::YoungSingle => Age::Youth,
            HouseholdKind::SeniorSingle | HouseholdKind::SeniorCouple => Age::Senior,
            HouseholdKind::Couple
            | HouseholdKind::Family
            | HouseholdKind::Single
            | HouseholdKind::SingleParent => Age::Adult,
        };
        let people = &mut self.people;
        let first = people.next_person;
        let members = people.family(who.0, first, (age, grown_ups, children), false, self.tick);
        let number = people.next_household;
        let household = Household {
            savings: savings.min(MOST_MONEY),
            debt: debt.min(MOST_MONEY),
            ..Household::new(number, who, place, members, people.today())
        };
        people.next_household += 1;
        people.next_person += (grown_ups + children) as u32;
        people.add(household);
    }

    fn done(mut self) -> Households {
        let formed = self.people.next_household.into();
        self.people.formed = self.people.formed.min(formed);
        let [savings, debt] = self.purse.map(|it| round(it) as i64);
        let last = self.people.entries().checked_sub(1);
        if let Some(last) = last.and_then(|at| self.people.change(at)) {
            last.savings += savings;
            last.debt += debt;
        }
        self.people.books = Books::open(self.people.wealth());
        self.people
    }
}

/// Splits people into households of a kind: how many grown-ups and children live in each.
fn split(kind: HouseholdKind, people: u64) -> Vec<(usize, usize)> {
    let usual = usual_members(kind);
    let together = (usual.count() - usual.children) as u64;
    let people = people as usize;
    // Children never live alone, and no household has too many.
    let share = usual.children / usual.count();
    let mut children = (people as f64 * share).round() as usize;
    let together = together as usize;
    let most = MOST_MEMBERS - together;
    while children > 0 && (people - children).div_ceil(together) * most < children {
        children -= 1;
    }
    let mut grown_ups = people - children;
    let count = grown_ups.div_ceil(together);
    (0..count)
        .map(|at| {
            let here = grown_ups.min(together);
            grown_ups -= here;
            let children_here = children.div_ceil(count - at);
            children -= children_here;
            (here, children_here)
        })
        .collect()
}

/// Gives the times of older saves to those who are without work.
pub(crate) fn remember_unemployment(
    people: &mut Households,
    saved: &SavedUnemployment,
    now: u64,
) -> Result<(), InvalidPeople> {
    let last = saved.last_tick;
    let is_valid = |&(age, count): &(u64, u64)| {
        age <= LONGEST_UNEMPLOYMENT && last.is_some_and(|last| age <= last) && count > 0
    };
    let total: u128 = saved.cohorts.iter().map(|it| u128::from(it.1)).sum();
    if last.is_some_and(|last| last > now)
        || !saved.cohorts.is_sorted_by(|a, b| a.0 > b.0)
        || !saved.cohorts.iter().all(is_valid)
        || total > prism_domain::js_math::MAX_SAFE_INTEGER as u128
    {
        return Err(InvalidPeople);
    }
    let today = people.today();
    let all = people.change_all();
    let mut idle = all
        .flat_map(|it| it.members.iter_mut())
        .filter(|it| it.is_worker(today) && it.job.is_none());
    for &(age, count) in &saved.cohorts {
        for person in idle
            .by_ref()
            .take(usize::try_from(count).unwrap_or(usize::MAX))
        {
            person.since = last.unwrap_or(now) - age;
        }
    }
    Ok(())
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

    fn city_of(population: f64, tick: u64) -> Result<Households, InvalidPeople> {
        let saved = SavedCounts {
            population,
            housing: None,
            households: None,
            life_cycle: None,
            unemployment: None,
        };
        let grid = Grid {
            width: 10,
            height: 10,
        };
        settle(&saved, 3, &grid, tick, |_| None)
    }

    #[test]
    fn people_from_the_oldest_saves_are_as_old_as_others_when_they_come() {
        let cities = [0, 12_000].map(|tick| city_of(1_000.0, tick).unwrap());
        assert_eq!([0, 1].map(|it| cities[it].today()), [0, 12_000]);
        let ages = cities.map(|it| {
            let all = it.all().flat_map(|it| it.members.iter());
            all.map(|person| person.years(it.today()))
                .collect::<Vec<_>>()
        });
        assert_eq!(ages[0], ages[1]);
    }

    #[test]
    fn a_small_file_cannot_hold_more_people_than_fit_in_memory() {
        assert!(city_of(1e7, 0).is_err());
    }

    #[test]
    fn children_never_live_alone() {
        assert_eq!(split(HouseholdKind::Family, 1), [(1, 0)]);
        assert_eq!(split(HouseholdKind::Family, 8), [(2, 2), (2, 2)]);
        assert_eq!(split(HouseholdKind::SingleParent, 5), [(1, 2), (1, 1)]);
        assert_eq!(split(HouseholdKind::SeniorCouple, 3), [(2, 0), (1, 0)]);
        for kind in KINDS {
            for people in 0..100 {
                let homes = split(kind, people);
                let count: usize = homes.iter().map(|it| it.0 + it.1).sum();
                assert_eq!(count as u64, people, "{kind:?}");
                assert!(
                    homes
                        .iter()
                        .all(|it| it.0 > 0 && it.0 + it.1 <= MOST_MEMBERS)
                );
            }
        }
    }
}
