//! How households find homes: they move in, move to better homes, and lose them. `Households`
//! knows who lives where; this only decides who moves.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use prism_domain::households::Relocations;
use prism_world::js_math::clamp01;
use serde::Serialize;

use crate::ecs::Workers;
use crate::homes::{Address, BANDS, Band, BandProfile, Home, Market, Offer, TASTES, Taste, Tenure};
use crate::households::Households;
use crate::people::{Household, MOST_MEMBERS, Place};

/// Share of the housed residents who may move by choice in one round.
const CHOOSY_SHARE: f64 = 0.02;
/// How much better a home has to score for people to move by choice.
const WORTH_MOVING: f64 = 0.1;
/// Scores that differ less than this are the same.
const ALIKE: f64 = 1e-9;

/// Owners ask who did not pay before. They only let them rent what takes less than twice a
/// fair share of their income, and the owner who evicted them does not take them back.
fn can_get(household: &Household, offer: &Offer) -> bool {
    match household.place {
        Place::Searching {
            lost: Some((from, true)),
        } => {
            let is_fair =
                offer.tenure == Tenure::Renter && offer.affordability(household.band) > 0.0;
            is_fair && from != offer.address
        }
        Place::Home(_) | Place::Searching { .. } => true,
    }
}

/// The homes that are free during a round.
struct Vacancies<'a> {
    market: &'a Market,
    /// In the order of the offers.
    free: Vec<f64>,
    /// By taste, band, wanted tenure and size of a household: no offer that comes before this one
    /// in the ranking has room for it. Rounds would have to look at each full home for each
    /// household without this.
    first: [[[[usize; MOST_MEMBERS + 1]; 2]; 3]; TASTES.len()],
}

impl<'a> Vacancies<'a> {
    fn of(households: &Households, market: &'a Market) -> Self {
        let mut free: Vec<_> = market.offers().iter().map(|it| it.capacity).collect();
        for (home, residents) in households.housed() {
            if let Some(at) = market.place_of(home.address, home.tenure) {
                free[at] -= residents;
            }
        }
        Self {
            market,
            free,
            first: [[[[0; MOST_MEMBERS + 1]; 2]; 3]; TASTES.len()],
        }
    }

    /// The best home with room for so many people that `is_worth` its score and that they
    /// can get.
    fn best(
        &mut self,
        (band, wanted, taste, size): (Band, Tenure, Taste, usize),
        is_worth: impl Fn(f64) -> bool,
        can_get: impl Fn(&Offer) -> bool,
    ) -> Option<usize> {
        let ranked = self.market.ranked(band, wanted, taste);
        let first = &mut self.first[taste as usize][band as usize][wanted as usize][size];
        let has_room = |at: usize| self.free[at] >= size as f64;
        while ranked.get(*first).is_some_and(|&(_, at)| !has_room(at)) {
            *first += 1;
        }
        ranked[*first..]
            .iter()
            .take_while(|&&(score, _)| is_worth(score))
            .map(|&(_, at)| at)
            .find(|&at| has_room(at) && can_get(&self.market.offers()[at]))
    }

    fn take(&mut self, at: usize, people: f64) {
        self.free[at] -= people;
    }

    fn leave(&mut self, at: usize, people: f64) {
        self.free[at] += people;
        for (taste, by_band) in TASTES.into_iter().zip(&mut self.first) {
            for (band, by_tenure) in BANDS.into_iter().zip(by_band) {
                for (wanted, by_size) in [Tenure::Renter, Tenure::Owner].into_iter().zip(by_tenure)
                {
                    let Some(rank) = self.market.rank_of(at, band, wanted, taste) else {
                        continue;
                    };
                    for (size, first) in by_size.iter_mut().enumerate() {
                        if self.free[at] >= size as f64 {
                            *first = rank.min(*first);
                        }
                    }
                }
            }
        }
    }

    /// The largest household of a band that some home has room for.
    fn largest(&mut self, band: Band) -> usize {
        let sizes = (1..=MOST_MEMBERS).rev();
        let mut sizes = sizes.skip_while(|&size| {
            let who = (band, Tenure::Renter, Taste::None, size);
            self.best(who, |_| true, |_| true).is_none()
        });
        sizes.next().unwrap_or(0)
    }
}

/// What happened in one round, in residents.
#[derive(Clone, Debug, Default, PartialEq)]
struct Round {
    moved: f64,
    displaced: f64,
    rehoused: f64,
    failed: f64,
    /// Those of them whom owners refused.
    refused: f64,
    moved_in: BTreeMap<Address, f64>,
    moved_out: BTreeMap<Address, f64>,
    displaced_from: BTreeMap<Address, f64>,
    stress_moved: f64,
}

/// Current observations for this round only. An unobserved destination is not assumed
/// to have lower stress. The city's existing Leaving owner identifies sustained stress.
pub(crate) struct StressRelocation {
    pub(crate) eligible: BTreeSet<usize>,
    pub(crate) shares: BTreeMap<usize, f64>,
}

impl StressRelocation {
    fn accepts(&self, from: Home, offer: &Offer) -> bool {
        let source = from.address.cell;
        let destination = offer.address.cell;
        source != destination
            && offer.tenure == from.tenure
            && !offer.burdens(from.band)
            && self
                .shares
                .get(&source)
                .zip(self.shares.get(&destination))
                .is_some_and(|(&before, &after)| after + 0.1 <= before)
    }
}

/// How residents are brought in line with the homes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    /// Nobody moves, unless all just came to the city.
    IfNeeded,
    /// Only those who have to, or whose home costs far too much.
    Forced,
    /// Some also move to a home that they like better.
    Free,
}

/// Who moved, and how that went.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Residents {
    totals: Relocations,
    /// What happens before the next round, such as a building that is torn down.
    pending: Round,
    latest: Round,
    report: HousingReport,
}

impl Residents {
    /// None if something happened less than never.
    pub fn load(totals: Relocations) -> Option<Self> {
        let is_amount = |value: f64| value.is_finite() && value >= 0.0;
        let Relocations {
            moved,
            displaced,
            rehoused,
            failed,
        } = totals;
        let is_valid = [moved, displaced, rehoused, failed]
            .into_iter()
            .all(is_amount);
        is_valid.then(|| Self {
            totals,
            ..Self::default()
        })
    }

    pub fn totals(&self) -> Relocations {
        self.totals
    }

    /// Successful priority moves in the latest ordinary relocation round, not a forecast.
    /// Like other round-only observations this resets on load.
    pub fn stress_priority_moved(&self) -> f64 {
        self.latest.stress_moved
    }

    /// How things were after the last round.
    pub fn report(&self) -> &HousingReport {
        &self.report
    }

    /// Counts everyone again, where they are.
    pub fn recount(&mut self, households: &Households, market: &Market) {
        self.report = self.new_report(households, market);
    }

    /// Lets people come, go and move, as many as the city expects and as `moves` allows.
    pub fn settle(
        &mut self,
        households: &mut Households,
        market: &Market,
        moves: Moves,
        tick: u64,
    ) {
        self.settle_with_stress(households, market, moves, tick, None);
    }

    pub(crate) fn settle_with_stress(
        &mut self,
        households: &mut Households,
        market: &Market,
        moves: Moves,
        tick: u64,
        priority: Option<&StressRelocation>,
    ) {
        let are_new = std::mem::take(&mut households.are_new);
        if moves != Moves::IfNeeded || are_new {
            self.run_round(households, market, moves == Moves::Free, tick, priority);
        }
        self.recount(households, market);
    }

    fn run_round(
        &mut self,
        households: &mut Households,
        market: &Market,
        is_free: bool,
        tick: u64,
        priority: Option<&StressRelocation>,
    ) {
        // Record who was housed at the source before anyone moves. A newcomer or
        // a household placed after loss of a home must not receive priority again.
        let originals: BTreeMap<_, _> =
            priority
                .filter(|_| is_free)
                .map_or_else(BTreeMap::new, |policy| {
                    households
                        .at_home()
                        .filter(|(home, _)| policy.eligible.contains(&home.address.cell))
                        .map(|(home, household)| (household.number, home))
                        .collect()
                });
        let mut round = std::mem::take(&mut self.pending);
        let housed_before = households.people() - households.homeless();
        vacate(households, market);
        if households.flow < 0 {
            let people = households.flow.unsigned_abs() as f64;
            let gone = households.send_away(people, leaving(households, market).into_iter());
            // Households leave as a whole.
            households.flow = (households.flow + gone as i64).min(0);
        }

        let mut vacancies = Vacancies::of(households, market);
        place(households, &mut vacancies, &mut round);
        let settled = households.entries();
        welcome(households, &mut vacancies, tick);
        let moved = flee_costs(households, settled, &mut vacancies, &mut round);
        if is_free {
            let budget = housed_before * CHOOSY_SHARE;
            move_by_choice(
                households,
                &moved,
                budget,
                &mut vacancies,
                &mut round,
                priority.map(|policy| (policy, &originals)),
            );
        }

        self.totals.moved += round.moved;
        self.totals.rehoused += round.rehoused;
        self.totals.failed += round.failed;
        self.latest = round;
    }

    /// Takes everyone out of a building that goes away.
    pub fn displace(&mut self, households: &mut Households, cell: usize) {
        if let Some((address, people)) = households.displace(cell) {
            self.note_loss(address, people);
        }
    }

    /// Notes that people lost these homes.
    pub(crate) fn note_evicted(&mut self, lost: &BTreeMap<Home, f64>) {
        for (home, &people) in lost {
            self.note_loss(home.address, people);
        }
    }

    fn note_loss(&mut self, address: Address, people: f64) {
        self.totals.displaced += people;
        self.pending.displaced += people;
        note(&mut self.pending.displaced_from, address, people);
        note(&mut self.pending.moved_out, address, people);
    }

    /// A building's cohorts in the same band/tenure order used for reports.
    fn homes_at(households: &Households, address: Address) -> impl Iterator<Item = (&Home, &f64)> {
        let first = Home {
            address,
            band: Band::Lower,
            tenure: Tenure::Renter,
        };
        let last = Home {
            address,
            band: Band::Upper,
            tenure: Tenure::Owner,
        };
        households.housed().range(first..=last)
    }

    /// All homes with their offers, including homes whose offer no longer exists.
    /// Both stores are sorted by address: the market advances at most once per building.
    fn homes_and_offers<'a>(
        households: &'a Households,
        market: &'a Market,
    ) -> impl Iterator<Item = (&'a Home, &'a f64, Option<&'a Offer>)> {
        let mut buildings = market.buildings().peekable();
        households.housed().iter().map(move |(home, amount)| {
            while buildings
                .peek()
                .is_some_and(|(rent, ..)| rent.address < home.address)
            {
                buildings.next();
            }
            let offer = buildings.peek().and_then(|&(rent, own, _)| {
                (rent.address == home.address).then_some([rent, own][home.tenure as usize])
            });
            (home, amount, offer)
        })
    }

    fn new_report(&self, households: &Households, market: &Market) -> HousingReport {
        let round = &self.latest;
        // Each sum observes the same subsequence of the original ordered cohorts;
        // do not reconstruct the city totals from band sums (floating-point order).
        let mut by_tenure = [0.0; 2];
        let mut housed = [[0.0; 2]; 3];
        let mut burdened = [0.0; 3];
        for (home, amount, offer) in Self::homes_and_offers(households, market) {
            let (band, tenure) = (home.band as usize, home.tenure as usize);
            housed[band][tenure] += amount;
            by_tenure[tenure] += amount;
            if offer.is_some_and(|it| it.burdens(home.band)) {
                burdened[band] += amount;
            }
        }
        let unplaced = households.homeless_by_band();
        let by_band = BANDS.map(|band| {
            let at = band as usize;
            let [renter_residents, owner_residents] = housed[at];
            BandReport {
                band,
                housed_residents: renter_residents + owner_residents,
                unplaced_residents: unplaced[at],
                renter_residents,
                owner_residents,
                cost_burdened_residents: burdened[at],
            }
        });
        let by_building = market.buildings().map(|(rental, owned, _)| {
            let address = rental.address;
            let mut living = [0.0; 2];
            let mut cost_burdened_residents = 0.0;
            for (home, amount) in Self::homes_at(households, address) {
                let tenure = home.tenure as usize;
                living[tenure] += amount;
                let offer = [rental, owned][tenure];
                if offer.burdens(home.band) {
                    cost_burdened_residents += amount;
                }
            }
            let [renter_residents, owner_residents] = living;
            let of = |amounts: &BTreeMap<_, f64>| amounts.get(&address).copied().unwrap_or(0.0);
            BuildingReport {
                cell: address.cell,
                assigned_residents: renter_residents + owner_residents,
                renter_residents,
                owner_residents,
                rental_occupancy_rate: occupancy(renter_residents, rental.capacity),
                ownership_occupancy_rate: occupancy(owner_residents, owned.capacity),
                cost_burdened_residents,
                moved_in_residents_this_cycle: of(&round.moved_in),
                moved_out_residents_this_cycle: of(&round.moved_out),
                displaced_residents_this_cycle: of(&round.displaced_from),
            }
        });

        let [renter_residents, owner_residents] = by_tenure;
        let housed_residents = renter_residents + owner_residents;
        let share = |residents: f64| {
            if housed_residents > 0.0 {
                residents / housed_residents
            } else {
                0.0
            }
        };
        let vacancy = |tenure, residents: f64| {
            let offers = market.offers().iter().filter(|it| it.tenure == tenure);
            let capacity = offers.fold(0.0, |sum, offer| sum + offer.capacity);
            if capacity > 0.0 {
                f64::max(0.0, 1.0 - residents / capacity)
            } else {
                0.0
            }
        };
        HousingReport {
            population: households.people(),
            housed_residents,
            unplaced_residents: households.homeless(),
            renter_residents,
            owner_residents,
            renter_share: share(renter_residents),
            owner_share: share(owner_residents),
            rental_vacancy_rate: vacancy(Tenure::Renter, renter_residents),
            ownership_vacancy_rate: vacancy(Tenure::Owner, owner_residents),
            moved_residents_this_cycle: round.moved,
            displaced_residents_this_cycle: round.displaced,
            rehoused_displaced_residents_this_cycle: round.rehoused,
            failed_search_residents_this_cycle: round.failed,
            refused_residents_this_cycle: round.refused,
            cost_burdened_residents: by_band
                .iter()
                .fold(0.0, |sum, band| sum + band.cost_burdened_residents),
            totals: self.totals,
            by_building: by_building.collect(),
            by_band: by_band.to_vec(),
        }
    }

    /// How affordable the homes are, with the residents as they are now.
    pub fn affordability(
        &self,
        cores: &Workers,
        households: &Households,
        market: &Market,
    ) -> Affordability {
        let population = households.people();
        let affordable = |offer: &Offer| offer.capacity * offer.fairness();
        // Homes for sale come first here.
        let pairs = || market.buildings().map(|(rental, owned, _)| [owned, rental]);
        let physical = pairs()
            .flatten()
            .fold(0.0, |sum, offer| sum + offer.capacity);
        let effective = pairs()
            .flatten()
            .fold(0.0, |sum, offer| sum + affordable(offer));
        let effective = f64::min(physical, f64::max(0.0, effective));

        let targets = shares_of(population);
        // The city-wide band totals still include residents of homes without offers.
        let mut spending = [Spending::default(); 3];
        for (home, amount, offer) in Self::homes_and_offers(households, market) {
            spending[home.band as usize].note(home, *amount, offer);
        }
        let unplaced = households.homeless_by_band();
        let by_band = BANDS.map(|band| {
            let at = band as usize;
            let (assigned_residents, average_rent_burden, cost_burdened_residents) =
                spending[at].report();
            BandAffordability {
                band,
                target_residents: targets[at],
                assigned_residents,
                unplaced_residents: unplaced[at],
                average_rent_burden,
                cost_burdened_residents,
            }
        });
        let pairs: Vec<_> = pairs().collect();
        // Counts what changed since it was last asked, before several ask.
        households.housed();
        let by_building = cores.each(&pairs, |offers| {
            let address = offers[0].address;
            let mut spending = Spending::default();
            for (home, amount) in Self::homes_at(households, address) {
                // In pairs(), owners precede renters. Cohorts remain in their original order.
                let offer = offers[1 - home.tenure as usize];
                spending.note(home, *amount, Some(offer));
            }
            let (assigned_residents, average_rent_burden, cost_burdened_residents) =
                spending.report();
            let capacity = offers[0].capacity + offers[1].capacity;
            let is_home = capacity > 0.0;
            BuildingAffordability {
                cell: address.cell,
                assigned_residents,
                occupancy_rate: if is_home {
                    clamp01(assigned_residents / capacity)
                } else {
                    0.0
                },
                affordability_score: if is_home {
                    clamp01((affordable(offers[0]) + affordable(offers[1])) / capacity)
                } else {
                    1.0
                },
                average_rent_burden,
                cost_burdened_residents,
            }
        });
        let last = &self.report;
        Affordability {
            population,
            physical_capacity: physical,
            effective_affordable_capacity: effective,
            housed_residents: last.housed_residents,
            unplaced_residents: last.unplaced_residents,
            affordability_index: if physical > 0.0 {
                clamp01(effective / physical)
            } else {
                1.0
            },
            cost_burdened_residents: last.cost_burdened_residents,
            cost_burden_share: if last.housed_residents > 0.0 {
                clamp01(last.cost_burdened_residents / last.housed_residents)
            } else {
                0.0
            },
            by_band: by_band.to_vec(),
            by_building,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Spending {
    assigned: f64,
    burden: f64,
    burdened: f64,
}

impl Spending {
    fn note(&mut self, home: &Home, residents: f64, offer: Option<&Offer>) {
        self.assigned += residents;
        if let Some(offer) = offer {
            self.burden += offer.burden(home.band) * residents;
            if offer.burdens(home.band) {
                self.burdened += residents;
            }
        }
    }

    fn report(&self) -> (f64, f64, f64) {
        let average = if self.assigned > 0.0 {
            self.burden / self.assigned
        } else {
            0.0
        };
        (self.assigned, average, self.burdened)
    }
}

fn occupancy(residents: f64, capacity: f64) -> f64 {
    if capacity > 0.0 {
        f64::min(1.0, residents / capacity)
    } else {
        0.0
    }
}

fn note(amounts: &mut BTreeMap<Address, f64>, address: Address, residents: f64) {
    if residents > 0.0 {
        *amounts.entry(address).or_insert(0.0) += residents;
    }
}

/// Takes people out of homes that are gone, while their building stays.
fn vacate(households: &mut Households, market: &Market) {
    let mut homes = households.housed().keys();
    if homes.all(|it| market.place_of(it.address, it.tenure).is_some()) {
        return;
    }
    let without = households.enumerate().filter(|(_, it)| {
        let home = it.home();
        home.is_some_and(|it| market.place_of(it.address, it.tenure).is_none())
    });
    let without: Vec<_> = without.map(|(at, _)| at).collect();
    for at in without {
        if let Some(household) = households.change(at) {
            household.place = Place::Searching { lost: None };
        }
    }
}

/// Who leaves the city first: those without a home, but of these last those who lost one,
/// and then those who like their home the least. The newest are first among equals.
fn leaving(households: &Households, market: &Market) -> Vec<u32> {
    let mut leaving: Vec<_> = households
        .all()
        .map(|it| {
            let (has_home, score) = match it.home() {
                None => (
                    matches!(it.place, Place::Searching { lost: Some(_) }) as u8,
                    0.0,
                ),
                Some(home) => (2, score_of(&home, it.taste(), market)),
            };
            (has_home, score, Reverse(it.number))
        })
        .collect();
    leaving.sort_by(|a, b| {
        let order = a.0.cmp(&b.0).then(a.1.total_cmp(&b.1));
        order.then(a.2.cmp(&b.2))
    });
    leaving.into_iter().map(|(.., number)| number.0).collect()
}

/// What a household looks for, and how many people it has.
fn wishes(it: &Household) -> (Band, Tenure, Taste, usize) {
    (it.band, it.tenure, it.taste(), it.members.len())
}

/// How well people like their home.
fn score_of(home: &Home, taste: Taste, market: &Market) -> f64 {
    let offer = market.offer(home.address, home.tenure);
    offer.map_or(0.0, |it| it.score(home.band, home.tenure, taste))
}

/// Gives households without a home the best that is free. Those who lost theirs choose
/// first, and then those who came first.
fn place(households: &mut Households, vacancies: &mut Vacancies, round: &mut Round) {
    if households.homeless() == 0.0 {
        return;
    }
    let mut queue: Vec<_> = households
        .enumerate()
        .filter_map(|(at, it)| match it.place {
            Place::Home(_) => None,
            Place::Searching { lost } => Some((lost.is_none(), at)),
        })
        .collect();
    queue.sort_unstable();
    for (is_new, at) in queue {
        let Some(household) = households.at(at) else {
            continue;
        };
        let who = wishes(household);
        let found = vacancies.best(who, |_| true, |offer| can_get(household, offer));
        let Some(found) = found else {
            round.failed += household.size();
            // Somebody else could have had a home.
            if vacancies.best(who, |_| true, |_| true).is_some() {
                round.refused += household.size();
            }
            continue;
        };
        let offer = vacancies.market.offers()[found];
        let size = household.size();
        vacancies.take(found, size);
        if !is_new {
            round.rehoused += size;
            round.moved += size;
            note(&mut round.moved_in, offer.address, size);
        }
        move_to(households, at, offer);
    }
}

/// Lets those come to the city who find a home, as long as more are expected.
fn welcome(households: &mut Households, vacancies: &mut Vacancies, tick: u64) {
    while households.flow > 0 {
        let room = vacancies.largest(households.next_band());
        let Some(mut household) = households.next_newcomer(room, tick) else {
            return;
        };
        let who = wishes(&household);
        let Some(found) = vacancies.best(who, |_| true, |_| true) else {
            return;
        };
        let offer = vacancies.market.offers()[found];
        household.place = Place::Home(offer.address);
        household.tenure = offer.tenure;
        vacancies.take(found, household.size());
        households.welcome(household);
    }
}

/// Moves people out of homes that cost more than twice the fair price. Only the first
/// `settled` households lived there before. Returns where in the list those are who moved.
fn flee_costs(
    households: &mut Households,
    settled: usize,
    vacancies: &mut Vacancies,
    round: &mut Round,
) -> Vec<bool> {
    let market = vacancies.market;
    let mut moved = vec![false; households.entries()];
    for (at, moved) in moved.iter_mut().enumerate().take(settled) {
        let household = households.at(at);
        let Some((home, taste)) = household.and_then(|it| Some((it.home()?, it.taste()))) else {
            continue;
        };
        let Some(offer) = market.offer(home.address, home.tenure) else {
            continue;
        };
        if offer.burden(home.band) > 2.0 * BandProfile::of(home.band).fair_burden {
            let score = offer.score(home.band, home.tenure, taste);
            *moved = move_to_better(
                households,
                at,
                |other| other > score + ALIKE,
                vacancies,
                round,
            );
        }
    }
    // Those who just came like where they are.
    moved[settled..].fill(true);
    moved
}

/// Lets those who like their homes the least look for better ones, until so many moved.
fn move_by_choice(
    households: &mut Households,
    moved: &[bool],
    budget: f64,
    vacancies: &mut Vacancies,
    round: &mut Round,
    priority: Option<(&StressRelocation, &BTreeMap<u32, Home>)>,
) {
    let market = vacancies.market;
    let mut unhappy: Vec<_> = households
        .enumerate()
        .filter(|&(at, _)| !moved[at])
        .filter_map(|(at, it)| Some((score_of(&it.home()?, it.taste(), market), at)))
        .collect();
    unhappy.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut budget = budget;
    let mut prioritized = BTreeSet::new();
    if let Some((policy, originals)) = priority {
        // Compete for exactly the same discretionary budget, in existing score order.
        for &(score, at) in &unhappy {
            if budget <= 0.0 {
                break;
            }
            let Some(household) = households.at(at) else {
                continue;
            };
            let Some(from) = household.home() else {
                continue;
            };
            if originals.get(&household.number) != Some(&from) {
                continue;
            }
            let is_better = |other: f64| other + ALIKE >= score + WORTH_MOVING;
            if move_to_better_where(
                households,
                at,
                is_better,
                |offer| policy.accepts(from, offer),
                vacancies,
                round,
            ) {
                let size = households.at(at).map_or(0.0, Household::size);
                round.stress_moved += size;
                budget -= size;
                prioritized.insert(at);
            }
        }
    }
    for (score, at) in unhappy {
        if budget <= 0.0 {
            break;
        }
        if prioritized.contains(&at) {
            continue;
        }
        let is_better = |other: f64| other + ALIKE >= score + WORTH_MOVING;
        if move_to_better(households, at, is_better, vacancies, round) {
            budget -= households.at(at).map_or(0.0, Household::size);
        }
    }
}

/// Moves a household to the best home that is better. Returns whether there was one.
fn move_to_better(
    households: &mut Households,
    at: usize,
    is_better: impl Fn(f64) -> bool,
    vacancies: &mut Vacancies,
    round: &mut Round,
) -> bool {
    move_to_better_where(households, at, is_better, |_| true, vacancies, round)
}

fn move_to_better_where(
    households: &mut Households,
    at: usize,
    is_better: impl Fn(f64) -> bool,
    accepts: impl Fn(&Offer) -> bool,
    vacancies: &mut Vacancies,
    round: &mut Round,
) -> bool {
    let Some(household) = households.at(at) else {
        return false;
    };
    let who = wishes(household);
    let Place::Home(from) = household.place else {
        return false;
    };
    // The home itself is not better, so nobody moves to where they are.
    let Some(found) = vacancies.best(who, is_better, accepts) else {
        return false;
    };
    let size = household.size();
    if let Some(left) = vacancies.market.place_of(from, household.tenure) {
        vacancies.leave(left, size);
    }
    let offer = vacancies.market.offers()[found];
    vacancies.take(found, size);
    move_to(households, at, offer);
    round.moved += size;
    note(&mut round.moved_out, from, size);
    note(&mut round.moved_in, offer.address, size);
    true
}

fn move_to(households: &mut Households, at: usize, offer: Offer) {
    if let Some(household) = households.change(at) {
        household.place = Place::Home(offer.address);
        household.tenure = offer.tenure;
    }
}

/// How many of these people are in each band.
fn shares_of(population: f64) -> [f64; 3] {
    let upper = population * BandProfile::of(Band::Upper).share;
    let middle = population * BandProfile::of(Band::Middle).share;
    [f64::max(0.0, population - upper - middle), middle, upper]
}

/// Where residents are, in numbers. A cycle is a round.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HousingReport {
    pub population: f64,
    pub housed_residents: f64,
    pub unplaced_residents: f64,
    pub renter_residents: f64,
    pub owner_residents: f64,
    pub renter_share: f64,
    pub owner_share: f64,
    pub rental_vacancy_rate: f64,
    pub ownership_vacancy_rate: f64,
    pub moved_residents_this_cycle: f64,
    pub displaced_residents_this_cycle: f64,
    pub rehoused_displaced_residents_this_cycle: f64,
    pub failed_search_residents_this_cycle: f64,
    /// Those of them whom owners refused, while no other home has room for the rest.
    pub refused_residents_this_cycle: f64,
    pub cost_burdened_residents: f64,
    pub totals: Relocations,
    pub by_band: Vec<BandReport>,
    pub by_building: Vec<BuildingReport>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BandReport {
    pub band: Band,
    pub housed_residents: f64,
    pub unplaced_residents: f64,
    pub renter_residents: f64,
    pub owner_residents: f64,
    pub cost_burdened_residents: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildingReport {
    pub cell: usize,
    pub assigned_residents: f64,
    pub renter_residents: f64,
    pub owner_residents: f64,
    pub rental_occupancy_rate: f64,
    pub ownership_occupancy_rate: f64,
    pub cost_burdened_residents: f64,
    pub moved_in_residents_this_cycle: f64,
    pub moved_out_residents_this_cycle: f64,
    pub displaced_residents_this_cycle: f64,
}

/// What homes cost those who live in them.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Affordability {
    pub population: f64,
    pub physical_capacity: f64,
    pub effective_affordable_capacity: f64,
    pub housed_residents: f64,
    pub unplaced_residents: f64,
    /// Share of the homes that people can afford.
    pub affordability_index: f64,
    pub cost_burdened_residents: f64,
    pub cost_burden_share: f64,
    pub by_band: Vec<BandAffordability>,
    pub by_building: Vec<BuildingAffordability>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BandAffordability {
    pub band: Band,
    pub target_residents: f64,
    pub assigned_residents: f64,
    pub unplaced_residents: f64,
    pub average_rent_burden: f64,
    pub cost_burdened_residents: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildingAffordability {
    pub cell: usize,
    pub assigned_residents: f64,
    pub occupancy_rate: f64,
    pub affordability_score: f64,
    pub average_rent_burden: f64,
    pub cost_burdened_residents: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes::{LivingQuality, Quote};

    /// Homes in these cells for this rent. All have the same size.
    fn market(homes: &[(usize, f64)]) -> Market {
        let definition = crate::definitions::Definitions::stock()
            .building("residential_apartment")
            .expect("a kind");
        let quality = LivingQuality {
            person_accessibility: 0.9,
            service_quality: 0.8,
            neighborhood_quality: 0.7,
            utility_ratio: 1.0,
            schools: None,
            clinics: None,
            parks: None,
            quiet: None,
        };
        let quotes = homes.iter().map(|&(cell, asking_rent)| {
            let quote = Quote {
                cell,
                asking_rent,
                most_rent: None,
                public_rent: None,
                quality,
            };
            (Address::new(cell, 100), definition, quote)
        });
        Market::new(0.05, quotes.collect()).expect("a market")
    }

    fn home(cell: usize, band: Band, tenure: Tenure) -> Home {
        Home {
            address: Address::new(cell, 100),
            band,
            tenure,
        }
    }

    /// Nobody lives where there is no room or no home.
    fn check(households: &Households, market: &Market) {
        let mut taken = BTreeMap::new();
        for (home, people) in households.housed() {
            *taken.entry((home.address, home.tenure)).or_insert(0.0) += people;
        }
        for ((address, tenure), people) in taken {
            let offer = market.offer(address, tenure).expect("a home");
            assert!(people <= offer.capacity, "{people} of {}", offer.capacity);
        }
    }

    #[test]
    fn everyone_who_comes_finds_a_home_or_does_not_come() {
        let market = market(&[(1, 700.0), (2, 900.0), (3, 1_500.0)]);
        let room = market
            .offers()
            .iter()
            .fold(0.0, |sum, it| sum + it.capacity);
        let mut households = Households::new(9);
        let mut residents = Residents::default();
        let mut people = 0.0;
        for round in 1..200 {
            households.flow = 5;
            residents.settle(&mut households, &market, Moves::Free, round * 50);
            check(&households, &market);
            assert!(households.people() >= people, "nobody leaves");
            assert!(households.people() <= people + 5.0);
            assert_eq!(households.homeless(), 0.0);
            people = households.people();
        }
        assert!(people > room - 3.0 && people <= room, "{people} of {room}");
        assert_eq!(residents.report().housed_residents, people);
    }

    #[test]
    fn whole_households_leave_and_those_without_a_home_go_first() {
        let market = market(&[(1, 700.0)]);
        let mut households = Households::new(9);
        let mut residents = Residents::default();
        let here = home(1, Band::Lower, Tenure::Renter);
        let stays = households.add_household(Some(here), &[40, 39, 5]);
        // There is no room for all of them.
        let large = market.offer(here.address, Tenure::Renter).unwrap().capacity as usize;
        for _ in 0..large {
            households.add_household(None, &[30, 30]);
        }
        households.flow = -3;
        residents.settle(&mut households, &market, Moves::Forced, 50);
        check(&households, &market);
        assert_eq!(households.people() as usize, 3 + 2 * large - 4);
        assert!(households.find(stays).is_some());
        assert_eq!(households.flow, 0);
    }

    #[test]
    fn those_who_lost_their_home_choose_first() {
        let market = market(&[(1, 700.0)]);
        let mut households = Households::new(9);
        let mut residents = Residents::default();
        let gone = home(2, Band::Lower, Tenure::Renter);
        let mut newcomers = Vec::new();
        for _ in 0..40 {
            newcomers.push(households.add_household(None, &[30]));
        }
        let old = households.add_household(Some(gone), &[60, 61]);
        residents.displace(&mut households, 2);
        assert_eq!(residents.totals().displaced, 2.0);
        residents.settle(&mut households, &market, Moves::Forced, 50);
        assert!(households.find(old).unwrap().home().is_some());
        assert_eq!(residents.totals().rehoused, 2.0);
        assert_eq!(residents.report().displaced_residents_this_cycle, 2.0);
        assert_eq!(
            residents.report().failed_search_residents_this_cycle,
            households.homeless()
        );
        // The first who came have the homes.
        let housed: Vec<_> = newcomers
            .iter()
            .map(|&it| households.find(it).unwrap().home().is_some())
            .collect();
        assert!(housed.is_sorted_by(|a, b| a >= b), "{housed:?}");
    }

    /// Loading a city must not let people move.
    #[test]
    fn those_who_all_lost_their_home_wait_for_the_next_month() {
        let market = market(&[(2, 600.0)]);
        let mut households = Households::new(9);
        let mut residents = Residents::default();
        households.add_household(None, &[40]);
        residents.settle(&mut households, &market, Moves::IfNeeded, 50);
        assert_eq!(households.homeless(), 1.0);
        residents.settle(&mut households, &market, Moves::Forced, 50);
        assert_eq!(households.homeless(), 0.0);
        // Those who just came to a new city look for a home at once.
        let mut households = Households::new(9);
        households.arrive(3, 0);
        residents.settle(&mut households, &market, Moves::IfNeeded, 50);
        assert_eq!(households.homeless(), 0.0);
    }

    #[test]
    fn people_flee_from_homes_that_cost_far_too_much() {
        let market = market(&[(1, 5_000.0), (2, 600.0)]);
        let mut households = Households::new(9);
        let mut residents = Residents::default();
        let dear = home(1, Band::Lower, Tenure::Renter);
        let number = households.add_household(Some(dear), &[40]);
        residents.settle(&mut households, &market, Moves::IfNeeded, 50);
        assert_eq!(households.find(number).unwrap().home(), Some(dear));
        residents.settle(&mut households, &market, Moves::Forced, 50);
        assert_eq!(
            households
                .find(number)
                .unwrap()
                .home()
                .unwrap()
                .address
                .cell,
            2
        );
        assert_eq!(residents.totals().moved, 1.0);
    }

    #[test]
    fn homes_that_are_gone_are_empty() {
        let market = market(&[(1, 700.0)]);
        let mut households = Households::new(9);
        let gone = home(3, Band::Middle, Tenure::Owner);
        let number = households.add_household(Some(gone), &[40]);
        Residents::default().settle(&mut households, &market, Moves::Forced, 50);
        assert_eq!(
            households
                .find(number)
                .unwrap()
                .home()
                .unwrap()
                .address
                .cell,
            1
        );
    }

    #[test]
    fn housing_reports_keep_missing_offers_and_empty_buildings_distinct() {
        let mut households = Households::new(1);
        let lives = |households: &mut Households, cell, band, tenure, count| {
            for _ in 0..count {
                households.add_household(Some(home(cell, band, tenure)), &[30]);
            }
        };
        lives(&mut households, 1, Band::Lower, Tenure::Renter, 3);
        lives(&mut households, 1, Band::Lower, Tenure::Owner, 2);
        lives(&mut households, 3, Band::Lower, Tenure::Renter, 4);
        lives(&mut households, 1, Band::Upper, Tenure::Renter, 1);
        households.add_household(None, &[30, 1]);
        let market = market(&[(1, 800.0), (2, 800.0)]);
        let mut residents = Residents::default();
        residents.recount(&households, &market);
        let report = residents.report();
        assert_eq!((report.population, report.unplaced_residents), (12.0, 2.0));
        assert_eq!(
            (report.renter_residents, report.owner_residents),
            (8.0, 2.0)
        );
        let by_band: Vec<_> = report
            .by_band
            .iter()
            .map(|it| it.housed_residents)
            .collect();
        assert_eq!(by_band, [9.0, 0.0, 1.0]);
        let buildings = report.by_building.iter();
        let buildings: Vec<_> = buildings
            .map(|it| (it.cell, it.assigned_residents))
            .collect();
        assert_eq!(buildings, [(1, 6.0), (2, 0.0)]);
        let affordability = residents.affordability(&Workers::default(), &households, &market);
        assert_eq!(affordability.by_band[0].assigned_residents, 9.0);
        assert_eq!(affordability.by_building[1].assigned_residents, 0.0);
        let nothing = Market::new(0.05, Vec::new()).expect("a market");
        residents.recount(&households, &nothing);
        assert_eq!(residents.report().housed_residents, 10.0);
        assert_eq!(residents.report().cost_burdened_residents, 0.0);
        assert!(residents.report().by_building.is_empty());
    }

    #[test]
    fn nobody_is_passed_over_by_those_who_choose_later() {
        use prism_world::random::SeededRandom;

        let mut random = SeededRandom::new(5);
        let (mut without, mut compared) = (0, 0);
        for _ in 0..60 {
            let homes = (1..=1 + random.next_below(4)).map(|cell| {
                let rent = 600.0 + 1_500.0 * random.next_f64();
                (cell, rent)
            });
            let market = market(&homes.collect::<Vec<_>>());
            let mut households = Households::new(9);
            let numbers: Vec<_> = (0..40)
                .map(|_| {
                    let ages = vec![30; 1 + random.next_below(4)];
                    households.add_household(None, &ages)
                })
                .collect();
            let all = households.people();
            // What they want may change with the home that they get.
            let wanted: Vec<_> = numbers
                .iter()
                .map(|&it| *households.find(it).unwrap())
                .collect();
            Residents::default().settle(&mut households, &market, Moves::Forced, 50);
            check(&households, &market);
            assert_eq!(households.people(), all, "nobody gets lost");
            let got: Vec<_> = numbers
                .iter()
                .map(|&it| households.find(it).unwrap().home())
                .collect();
            for (at, who) in wanted.iter().enumerate() {
                without += usize::from(got[at].is_none());
                let score = |home: &Home| {
                    let offer = market.offer(home.address, home.tenure).unwrap();
                    offer.score(who.band, who.tenure, who.taste())
                };
                let own = got[at].as_ref().map_or(f64::MIN, score);
                let later = wanted[at..].iter().zip(&got[at..]);
                // They would have fit where larger households are.
                for (_, home) in later.filter(|it| it.0.members.len() >= who.members.len()) {
                    if let Some(home) = home {
                        compared += 1;
                        assert!(score(home) <= own + ALIKE);
                    }
                }
            }
        }
        assert!(without > 50 && compared > 500, "{without} {compared}");
    }

    /// Two buildings that cost the same. A school reaches only the first, and a clinic only
    /// the second.
    fn schools_or_clinics() -> Market {
        let definition = crate::definitions::Definitions::stock()
            .building("residential_apartment")
            .expect("a kind");
        let homes = [(1, 1.0), (2, 0.0)].map(|(cell, schools)| {
            let quality = LivingQuality {
                person_accessibility: 0.5,
                service_quality: 0.5,
                neighborhood_quality: 0.5,
                utility_ratio: 1.0,
                schools: Some(schools),
                clinics: Some(1.0 - schools),
                parks: None,
                quiet: None,
            };
            let quote = Quote {
                cell,
                asking_rent: 300.0,
                most_rent: None,
                public_rent: None,
                quality,
            };
            (Address::new(cell, 100), definition, quote)
        });
        Market::new(0.05, homes.to_vec()).expect("a market")
    }

    #[test]
    fn families_move_to_schools_and_old_people_to_clinics() {
        for (ages, cell) in [(vec![35, 34, 8], 1), (vec![72, 70], 2), (vec![70], 2)] {
            let market = schools_or_clinics();
            let mut households = Households::new(9);
            let number = households.add_household(None, &ages);
            Residents::default().settle(&mut households, &market, Moves::Forced, 50);
            let home = households.find(number).unwrap().home().unwrap();
            assert_eq!(home.address.cell, cell, "{ages:?}");
        }
        // Everyone else thinks that both are as good.
        for offer in schools_or_clinics().offers() {
            let score = |taste| offer.score(Band::Middle, offer.tenure, taste);
            let usual = score(Taste::None);
            assert_eq!(score(Taste::Jobs), usual);
            let schools = score(Taste::Schools) - usual;
            assert!((schools + score(Taste::Clinics) - usual).abs() < 1e-12);
            assert!((schools.abs() - 0.1).abs() < 1e-12);
        }
    }

    /// Parks and quiet count for less than schools and medical help, and for nobody else.
    #[test]
    fn families_like_parks_and_old_people_like_quiet_streets() {
        let definition = crate::definitions::Definitions::stock()
            .building("residential_apartment")
            .expect("a kind");
        let offer = |schools, parks, quiet| {
            let quality = LivingQuality {
                person_accessibility: 0.5,
                service_quality: 0.5,
                neighborhood_quality: 0.5,
                utility_ratio: 1.0,
                schools: Some(schools),
                clinics: Some(0.5),
                parks: Some(parks),
                quiet: Some(quiet),
            };
            let quote = Quote {
                cell: 1,
                asking_rent: 300.0,
                most_rent: None,
                public_rent: None,
                quality,
            };
            let homes = vec![(Address::new(1, 100), definition, quote)];
            Market::new(0.05, homes).expect("a market").offers()[0]
        };
        let bare = offer(0.5, 0.0, 0.0);
        let green = offer(0.5, 1.0, 0.0);
        let quiet = offer(0.5, 0.0, 1.0);
        assert!((green.liking(Taste::Schools) - bare.liking(Taste::Schools) - 0.3).abs() < 1e-12);
        assert!((quiet.liking(Taste::Clinics) - bare.liking(Taste::Clinics) - 0.3).abs() < 1e-12);
        for taste in [Taste::None, Taste::Jobs, Taste::Clinics] {
            assert_eq!(green.liking(taste), bare.liking(taste));
        }
        assert!(offer(1.0, 0.0, 0.0).liking(Taste::Schools) > green.liking(Taste::Schools));
    }

    /// People who have what they want stay, and the others move by choice.
    #[test]
    fn a_family_without_a_school_moves_by_choice() {
        let market = schools_or_clinics();
        for (cell, ages, moves) in [
            (2, vec![35, 34, 8], true),
            (1, vec![35, 34, 8], false),
            (2, vec![72, 70], false),
            (2, vec![40], false),
        ] {
            let mut households = Households::new(9);
            let number =
                households.add_household(Some(home(cell, Band::Lower, Tenure::Renter)), &ages);
            Residents::default().settle(&mut households, &market, Moves::Free, 50);
            let home = households.find(number).unwrap().home().unwrap();
            assert_eq!(home.address.cell != cell, moves, "{cell} {ages:?}");
        }
    }

    #[test]
    fn soc04_stress_priority_uses_the_existing_discretionary_round() {
        let market = schools_or_clinics();
        let mut households = Households::new(9);
        let senior = households.add_household(Some(home(1, Band::Lower, Tenure::Renter)), &[70]);
        let family =
            households.add_household(Some(home(2, Band::Lower, Tenure::Renter)), &[35, 34, 8]);
        let original = households.clone();
        let mut old = households.clone();
        let mut ordinary = Residents::default();
        ordinary.settle(&mut old, &market, Moves::Free, 50);
        assert_eq!(old.find(senior).unwrap().home().unwrap().address.cell, 2);
        assert_eq!(old.find(family).unwrap().home().unwrap().address.cell, 2);
        let priority = StressRelocation {
            eligible: [2].into_iter().collect(),
            shares: [(1, 0.1), (2, 0.8)].into_iter().collect(),
        };
        let mut operated = Residents::default();
        operated.settle_with_stress(&mut households, &market, Moves::Free, 50, Some(&priority));
        assert_eq!(
            households
                .find(family)
                .unwrap()
                .home()
                .unwrap()
                .address
                .cell,
            1
        );
        assert_eq!(
            households
                .find(senior)
                .unwrap()
                .home()
                .unwrap()
                .address
                .cell,
            1
        );
        assert_eq!(operated.stress_priority_moved(), 3.0);
        assert_eq!(operated.totals().moved, 3.0);
        assert_eq!(households.people(), original.people());
        assert_eq!(households.homeless(), original.homeless());
        check(&households, &market);

        let unknown = StressRelocation {
            eligible: [2].into_iter().collect(),
            shares: [(2, 0.8)].into_iter().collect(),
        };
        let mut no_measurement = original.clone();
        let mut outcome = Residents::default();
        outcome.settle_with_stress(
            &mut no_measurement,
            &market,
            Moves::Free,
            50,
            Some(&unknown),
        );
        assert_eq!(outcome.stress_priority_moved(), 0.0);
        assert_eq!(
            no_measurement.find(family).unwrap().home(),
            old.find(family).unwrap().home()
        );
        assert_eq!(
            no_measurement.find(senior).unwrap().home(),
            old.find(senior).unwrap().home()
        );

        let mut forced = original;
        let mut outcome = Residents::default();
        outcome.settle_with_stress(&mut forced, &market, Moves::Forced, 50, Some(&priority));
        assert_eq!(outcome.stress_priority_moved(), 0.0);
        assert_eq!(forced.find(family).unwrap().home().unwrap().address.cell, 2);
        assert_eq!(forced.find(senior).unwrap().home().unwrap().address.cell, 1);
    }

    #[test]
    fn soc04_stress_priority_refuses_full_or_unaffordable_destinations() {
        let small_market = schools_or_clinics();
        let source = home(2, Band::Lower, Tenure::Renter);
        let target = home(1, Band::Lower, Tenure::Renter);
        let priority = StressRelocation {
            eligible: [2].into_iter().collect(),
            shares: [(1, 0.1), (2, 0.8)].into_iter().collect(),
        };
        let mut households = Households::new(9);
        let family = households.add_household(Some(source), &[35, 34, 8]);
        let offer = small_market.offer(target.address, target.tenure).unwrap();
        assert!(priority.accepts(source, offer));
        for _ in 0..offer.capacity as usize {
            households.add_household(Some(target), &[40]);
        }
        let before = households.people();
        let mut residents = Residents::default();
        residents.settle_with_stress(
            &mut households,
            &small_market,
            Moves::Free,
            50,
            Some(&priority),
        );
        assert_eq!(residents.stress_priority_moved(), 0.0);
        assert_eq!(households.people(), before);
        check(&households, &small_market);
        assert_eq!(households.find(family).unwrap().size(), 3.0);

        let expensive = market(&[(1, 2000.0), (2, 300.0)]);
        let target = expensive.offer(target.address, target.tenure).unwrap();
        assert!(target.burdens(source.band));
        assert!(!priority.accepts(source, target));
        let mut households = Households::new(9);
        households.add_household(Some(source), &[35, 34, 8]);
        households.add_household(Some(home(1, Band::Upper, Tenure::Renter)), &[40]);
        let mut residents = Residents::default();
        residents.settle_with_stress(
            &mut households,
            &expensive,
            Moves::Free,
            50,
            Some(&priority),
        );
        assert_eq!(residents.stress_priority_moved(), 0.0);
        check(&households, &expensive);
    }

    #[test]
    fn a_loaded_city_knows_whom_its_homes_suit() {
        let mut city = crate::city::City::living().ok().unwrap();
        for _ in 0..300 {
            city.step().unwrap();
        }
        let known = |offer: &Offer| TASTES.map(|taste| offer.liking(taste));
        let all = |city: &crate::city::City| -> Vec<_> {
            city.market().offers().iter().map(known).collect()
        };
        assert!(
            all(&city)
                .iter()
                .any(|it| it[Taste::Clinics as usize] != 0.5)
        );
        let mut save = serde_json::to_value(city.saved()).unwrap();
        let load = |save: &serde_json::Value| {
            crate::city::City::load(save.to_string().as_bytes())
                .ok()
                .unwrap()
        };
        assert_eq!(all(&load(&save)), all(&city));
        // Older saves do not say it, and then all are in the middle until homes are priced.
        for home in save["homePrices"]["buildings"].as_array_mut().unwrap() {
            let home = home.as_object_mut().unwrap();
            assert!(
                ["schools", "clinics", "parks", "quiet"]
                    .iter()
                    .all(|it| home.remove(*it).is_some())
            );
        }
        let old = all(&load(&save));
        assert!(old.iter().all(|it| it[1] == 0.5 && it[2] == 0.5));
    }
}
