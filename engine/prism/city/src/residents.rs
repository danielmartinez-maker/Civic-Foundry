//! Who lives where: people move in, move to better homes, lose them and look for
//! new ones. From `HousingRelocationSystem.ts` and `HousingChoiceSystem.ts`.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use prism_domain::households::{Relocations, SavedHousing, SavedPlacement, SavedUnplaced};
use prism_world::drainage::Grid;
use prism_world::js_math::clamp01;
use serde::Serialize;

use crate::homes::{Address, BANDS, Band, BandProfile, Home, Market, Offer, Room, TENURES, Tenure};

/// Fewer residents than this are nobody.
pub(crate) const NOBODY: f64 = 1e-9;
/// Share of the housed residents who may move by choice in one round.
const CHOOSY_SHARE: f64 = 0.02;
/// How much better a home has to score for people to move by choice.
const WORTH_MOVING: f64 = 0.1;
const TOTAL_TOLERANCE: f64 = 1e-6;

/// People without a home. Those who lost theirs come first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Searching {
    /// Where they lost their home. They have lost one if `Reverse(true)`.
    displaced: Reverse<bool>,
    band: Band,
    wanted: Tenure,
    from: Option<Address>,
}

/// People without a home who have lost and want the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Search {
    pub band: Band,
    pub wanted: Tenure,
    pub is_displaced: bool,
    /// Where they lost their home.
    pub from: Option<Address>,
    pub residents: f64,
}

/// What happened in one round, in residents.
#[derive(Clone, Debug, Default, PartialEq)]
struct Round {
    moved: f64,
    displaced: f64,
    rehoused: f64,
    failed: f64,
    moved_in: BTreeMap<Address, f64>,
    moved_out: BTreeMap<Address, f64>,
    displaced_from: BTreeMap<Address, f64>,
}

/// Saved residents who live where nobody can, or do not fit there, or who are not
/// as many as the city has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidResidents;

/// How residents are brought in line with the homes and the population.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    /// Nobody moves if everyone is counted.
    IfNeeded,
    /// Only those who have to, or whose home costs far too much.
    Forced,
    /// Some also move to a home that they like better.
    Free,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Residents {
    housed: BTreeMap<Home, f64>,
    searching: BTreeMap<Searching, f64>,
    totals: Relocations,
    has_started: bool,
    /// What happens before the next round, such as a building that is torn down.
    pending: Round,
    latest: Round,
    report: HousingReport,
    /// Goes up whenever anyone's home changes.
    revision: u64,
}

impl Residents {
    /// `room_at` tells how many residents a building in use has room for, if it is
    /// residential.
    pub fn load(
        saved: SavedHousing,
        population: f64,
        grid: &Grid,
        room_at: impl Fn(usize) -> Option<Room>,
    ) -> Result<Self, InvalidResidents> {
        let is_amount = |value: f64| value.is_finite() && value >= 0.0;
        let mut loaded = Self {
            totals: saved.totals,
            has_started: true,
            ..Self::default()
        };
        for placement in saved.allocations {
            let address = Address::parse(&placement.building_id, grid).ok_or(InvalidResidents)?;
            let home = Home {
                address,
                band: placement.band,
                tenure: placement.tenure,
            };
            let is_new = loaded.housed.insert(home, placement.residents).is_none();
            if !is_new || !is_amount(placement.residents) {
                return Err(InvalidResidents);
            }
        }
        for home in loaded.housed.keys() {
            let room = room_at(home.address.cell).ok_or(InvalidResidents)?;
            let residents = loaded.residents_of(home.address, home.tenure);
            if residents > room.of_tenure(home.tenure) + NOBODY {
                return Err(InvalidResidents);
            }
        }
        for group in saved.unplaced {
            let from = group.displaced_from_building_id;
            let from = from
                .map(|name| Address::parse(&name, grid).ok_or(InvalidResidents))
                .transpose()?;
            if !is_amount(group.residents) || group.displaced && from.is_none() {
                return Err(InvalidResidents);
            }
            let who = Searching {
                displaced: Reverse(group.displaced),
                band: group.band,
                wanted: group.tenure_preference,
                from,
            };
            loaded.search(who, group.residents);
        }
        let totals = &loaded.totals;
        let is_valid = is_amount(totals.moved)
            && is_amount(totals.displaced)
            && is_amount(totals.rehoused)
            && is_amount(totals.failed)
            && (loaded.count() - population).abs() <= TOTAL_TOLERANCE;
        is_valid.then_some(loaded).ok_or(InvalidResidents)
    }

    pub fn saved(&self) -> SavedHousing {
        let housed = self.housed.iter();
        let searching = self.searching.iter();
        SavedHousing {
            allocations: housed
                .map(|(home, &residents)| SavedPlacement {
                    building_id: home.address.building_id(),
                    band: home.band,
                    tenure: home.tenure,
                    residents,
                })
                .collect(),
            unplaced: searching
                .map(|(who, &residents)| SavedUnplaced {
                    band: who.band,
                    tenure_preference: who.wanted,
                    residents,
                    displaced: who.displaced.0,
                    displaced_from_building_id: who.from.map(|from| from.building_id()),
                })
                .collect(),
            totals: self.totals,
        }
    }

    /// Everyone with a home, in the order of the homes.
    pub fn housed(&self) -> &BTreeMap<Home, f64> {
        &self.housed
    }

    pub(crate) fn searching(&self) -> impl Iterator<Item = Search> {
        self.searching.iter().map(|(who, &residents)| Search {
            band: who.band,
            wanted: who.wanted,
            is_displaced: who.displaced.0,
            from: who.from,
            residents,
        })
    }

    pub fn homeless(&self) -> f64 {
        sum(self.searching.values())
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// How things were after the last round.
    pub fn report(&self) -> &HousingReport {
        &self.report
    }

    /// Counts everyone again, where they are.
    pub fn recount(&mut self, population: f64, market: &Market) {
        self.report = self.new_report(population, market);
    }

    /// Brings residents in line with the population and the homes there are. The
    /// population is a whole number, so that the sums always come close enough.
    pub fn settle(&mut self, population: f64, market: &Market, moves: Moves) {
        if !self.has_started {
            self.start(population, market);
        } else if moves == Moves::IfNeeded && (self.count() - population).abs() <= TOTAL_TOLERANCE {
            self.recount(population, market);
        } else {
            self.run_round(population, market, moves == Moves::Free);
        }
    }

    /// Finds homes for everyone in a city that has no homes yet.
    fn start(&mut self, population: f64, market: &Market) {
        *self = Self {
            has_started: true,
            revision: self.revision + 1,
            ..Self::default()
        };
        let mut round = Round::default();
        self.place(newcomers(population), market, &mut round);
        self.latest = round;
        self.report = self.new_report(population, market);
        // The game forgets this first round once it has reported it.
        self.latest = Round::default();
    }

    fn run_round(&mut self, population: f64, market: &Market, is_free: bool) {
        let mut round = std::mem::take(&mut self.pending);
        self.revision += 1;
        let before: Vec<_> = self.housed.keys().copied().collect();
        let housed_before = sum(self.housed.values());

        self.vacate(market);
        let count = self.count();
        let mut arriving = Vec::new();
        if population > count + NOBODY {
            arriving = newcomers(population - count);
        } else if population + NOBODY < count {
            self.leave(count - population, market);
        }
        let mut queue: Vec<_> = std::mem::take(&mut self.searching).into_iter().collect();
        queue.extend(arriving);
        // Those who searched before are first among equals.
        queue.sort_by_key(|&(who, _)| who);
        round.failed += self.place(queue, market, &mut round);

        let moved = self.flee_costs(&before, market, &mut round);
        if is_free {
            let budget = f64::max(0.0, housed_before * CHOOSY_SHARE);
            self.move_by_choice(&before, &moved, budget, market, &mut round);
        }

        debug_assert!((self.count() - population).abs() <= TOTAL_TOLERANCE);
        self.totals.moved += round.moved;
        self.totals.rehoused += round.rehoused;
        self.totals.failed += round.failed;
        self.latest = round;
        self.report = self.new_report(population, market);
    }

    /// Takes everyone out of a building that goes away.
    pub fn displace(&mut self, cell: usize) {
        let lost: Vec<_> = self
            .housed
            .iter()
            .filter(|(home, _)| home.address.cell == cell)
            .map(|(&home, &residents)| (home, residents))
            .collect();
        let Some(&(Home { address, .. }, _)) = lost.first() else {
            return;
        };
        let mut residents = 0.0;
        for (home, amount) in lost {
            self.housed.remove(&home);
            residents += amount;
            let who = Searching {
                displaced: Reverse(true),
                band: home.band,
                wanted: home.tenure,
                from: Some(address),
            };
            self.search(who, amount);
        }
        self.revision += 1;
        self.totals.displaced += residents;
        self.pending.displaced += residents;
        note(&mut self.pending.displaced_from, address, residents);
        note(&mut self.pending.moved_out, address, residents);
    }

    /// Counts people who were born or died in their homes.
    pub(crate) fn adjust(&mut self, changes: &[(Home, f64)]) {
        for (home, change) in changes {
            if let Some(residents) = self.housed.get_mut(home) {
                *residents = f64::max(0.0, *residents + change);
            }
        }
        self.housed.retain(|_, residents| *residents > NOBODY);
        self.revision += 1;
    }

    fn count(&self) -> f64 {
        sum(self.housed.values()) + self.homeless()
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
        self.housed.get(home).copied().unwrap_or(0.0)
    }

    fn vacancy(&self, offer: &Offer) -> f64 {
        f64::max(
            0.0,
            offer.capacity - self.residents_of(offer.address, offer.tenure),
        )
    }

    fn search(&mut self, who: Searching, residents: f64) {
        if residents > NOBODY {
            *self.searching.entry(who).or_insert(0.0) += residents;
        }
    }

    fn move_in(&mut self, home: Home, residents: f64) {
        if residents > NOBODY {
            *self.housed.entry(home).or_insert(0.0) += residents;
        }
    }

    fn move_out(&mut self, home: &Home, residents: f64) {
        if let Some(living) = self.housed.get_mut(home).filter(|_| residents > NOBODY) {
            *living -= f64::min(*living, residents);
            if *living <= NOBODY {
                self.housed.remove(home);
            }
        }
    }

    /// Takes people out of homes that are gone. The others are never too full.
    fn vacate(&mut self, market: &Market) {
        self.housed.retain(|_, residents| *residents > NOBODY);
        let is_gone = |home: &Home| market.offer(home.address, home.tenure).is_none();
        let gone: Vec<_> = self
            .housed
            .extract_if(.., |home, _| is_gone(home))
            .collect();
        for (home, residents) in gone {
            self.search(homeless_from(&home), residents);
        }
    }

    /// Makes people leave the city: first those without a home, then those who like
    /// theirs the least.
    fn leave(&mut self, amount: f64, market: &Market) {
        let mut remaining = amount;
        let mut searching: Vec<_> = std::mem::take(&mut self.searching).into_iter().collect();
        // Those who lost a home stay longest.
        searching.sort_by_key(|(who, _)| Reverse(who.displaced));
        for (who, residents) in searching {
            let leaving = f64::min(remaining, residents);
            remaining -= leaving;
            self.search(who, residents - leaving);
        }
        if remaining <= NOBODY {
            return;
        }
        for home in self.least_liked(self.housed.keys(), market) {
            if remaining <= NOBODY {
                break;
            }
            let leaving = f64::min(remaining, self.living_in(&home));
            self.move_out(&home, leaving);
            remaining -= leaving;
        }
    }

    /// Homes by how well those who live there like them. Ones that are gone are left
    /// out.
    fn least_liked<'a>(&self, homes: impl Iterator<Item = &'a Home>, market: &Market) -> Vec<Home> {
        let score = |home: &Home| {
            let offer = market.offer(home.address, home.tenure)?;
            Some((offer.score(home.band, home.tenure), *home))
        };
        let mut scored: Vec<_> = homes.filter_map(score).collect();
        scored.sort_by_key(|(_, home)| by_name(home));
        scored.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        scored.into_iter().map(|(_, home)| home).collect()
    }

    /// Gives people the best homes that are free. Returns how many found none.
    fn place(&mut self, queue: Vec<(Searching, f64)>, market: &Market, round: &mut Round) -> f64 {
        let mut failed = 0.0;
        for (who, residents) in queue {
            let mut remaining = residents;
            for (_, offer) in market.ranked(who.band, who.wanted) {
                if remaining <= NOBODY {
                    break;
                }
                let vacancy = self.vacancy(offer);
                if vacancy <= NOBODY {
                    continue;
                }
                let assigned = f64::min(remaining, vacancy);
                self.move_in(home_in(offer, who.band), assigned);
                remaining -= assigned;
                if who.displaced.0 {
                    round.rehoused += assigned;
                    round.moved += assigned;
                    note(&mut round.moved_in, offer.address, assigned);
                }
            }
            if remaining > NOBODY {
                self.search(who, remaining);
                failed += remaining;
            }
        }
        failed
    }

    /// Moves people out of homes that cost more than twice the fair price. Returns
    /// the homes that someone left.
    fn flee_costs(
        &mut self,
        before: &[Home],
        market: &Market,
        round: &mut Round,
    ) -> BTreeSet<Home> {
        let mut homes = before.to_vec();
        homes.sort_by_key(by_name);
        let mut left = BTreeSet::new();
        for home in homes {
            let Some(offer) = market.offer(home.address, home.tenure) else {
                continue;
            };
            let fair = BandProfile::of(home.band).fair_burden;
            if BandProfile::of(home.band).burden(offer.monthly_cost) <= 2.0 * fair {
                continue;
            }
            let score = offer.score(home.band, home.tenure);
            let is_better = |other: f64| other + NOBODY >= score && other > score + NOBODY;
            let living = self.living_in(&home);
            if self.move_to_better(&home, living, is_better, market, round) > NOBODY {
                left.insert(home);
            }
        }
        left
    }

    fn move_by_choice(
        &mut self,
        before: &[Home],
        moved: &BTreeSet<Home>,
        budget: f64,
        market: &Market,
        round: &mut Round,
    ) {
        let mut budget = budget;
        for home in self.least_liked(before.iter(), market) {
            if budget <= NOBODY {
                break;
            }
            let living = self.living_in(&home);
            let offer = market.offer(home.address, home.tenure);
            let Some(offer) = offer.filter(|_| !moved.contains(&home)) else {
                continue;
            };
            let score = offer.score(home.band, home.tenure);
            let is_better = |other: f64| other + NOBODY >= score + WORTH_MOVING;
            let movable = f64::min(living, budget);
            budget -= self.move_to_better(&home, movable, is_better, market, round);
        }
    }

    /// Moves up to that many people to better homes. Returns how many moved.
    fn move_to_better(
        &mut self,
        home: &Home,
        residents: f64,
        is_better: impl Fn(f64) -> bool,
        market: &Market,
        round: &mut Round,
    ) -> f64 {
        let mut remaining = residents;
        let mut moved = 0.0;
        if remaining <= NOBODY {
            return moved;
        }
        // The home itself is not better, so nobody moves to where they are.
        let ranked = market.ranked(home.band, home.tenure);
        for (_, offer) in ranked.take_while(|&(score, _)| is_better(score)) {
            if remaining <= NOBODY {
                break;
            }
            let vacancy = self.vacancy(offer);
            if vacancy <= NOBODY {
                continue;
            }
            let amount = f64::min(f64::min(remaining, vacancy), self.living_in(home));
            if amount <= NOBODY {
                continue;
            }
            self.move_out(home, amount);
            self.move_in(home_in(offer, home.band), amount);
            remaining -= amount;
            moved += amount;
            round.moved += amount;
            note(&mut round.moved_out, home.address, amount);
            note(&mut round.moved_in, offer.address, amount);
        }
        moved
    }

    /// Residents of a band in homes that cost them more than is fair.
    fn burdened<'a>(market: &Market, homes: impl Iterator<Item = (&'a Home, &'a f64)>) -> f64 {
        homes.fold(0.0, |sum, (home, residents)| {
            let offer = market.offer(home.address, home.tenure);
            let is_burdened =
                offer.is_some_and(|it| BandProfile::of(home.band).is_burdened(it.monthly_cost));
            if is_burdened { sum + residents } else { sum }
        })
    }

    fn new_report(&self, population: f64, market: &Market) -> HousingReport {
        let round = &self.latest;
        let by_band = BANDS.map(|band| {
            let homes = || self.housed.iter().filter(|(home, _)| home.band == band);
            let living = |tenure| {
                let homes = homes().filter(|(home, _)| home.tenure == tenure);
                sum(homes.map(|(_, residents)| residents))
            };
            let searching = self.searching.iter();
            let [renter_residents, owner_residents] = TENURES.map(living);
            BandReport {
                band,
                housed_residents: renter_residents + owner_residents,
                unplaced_residents: sum(searching
                    .filter(|(who, _)| who.band == band)
                    .map(|(_, it)| it)),
                renter_residents,
                owner_residents,
                cost_burdened_residents: Self::burdened(market, homes()),
            }
        });
        let by_building = market.buildings().map(|(rental, owned, _)| {
            let address = rental.address;
            let homes = BANDS.iter().flat_map(|&band| {
                TENURES.iter().filter_map(move |&tenure| {
                    self.housed.get_key_value(&Home {
                        address,
                        band,
                        tenure,
                    })
                })
            });
            let [renter_residents, owner_residents] =
                TENURES.map(|tenure| self.residents_of(address, tenure));
            let of = |amounts: &BTreeMap<_, f64>| amounts.get(&address).copied().unwrap_or(0.0);
            BuildingReport {
                cell: address.cell,
                assigned_residents: renter_residents + owner_residents,
                renter_residents,
                owner_residents,
                rental_occupancy_rate: occupancy(renter_residents, rental.capacity),
                ownership_occupancy_rate: occupancy(owner_residents, owned.capacity),
                cost_burdened_residents: Self::burdened(market, homes),
                moved_in_residents_this_cycle: of(&round.moved_in),
                moved_out_residents_this_cycle: of(&round.moved_out),
                displaced_residents_this_cycle: of(&round.displaced_from),
            }
        });

        let living = |tenure| {
            let homes = self.housed.iter().filter(|(home, _)| home.tenure == tenure);
            sum(homes.map(|(_, residents)| residents))
        };
        let [renter_residents, owner_residents] = TENURES.map(living);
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
            population,
            housed_residents,
            unplaced_residents: self.homeless(),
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
            cost_burdened_residents: by_band
                .iter()
                .fold(0.0, |sum, band| sum + band.cost_burdened_residents),
            totals: self.totals,
            by_building: by_building.collect(),
            by_band: by_band.to_vec(),
        }
    }

    /// How affordable the homes are, with the residents as they are now.
    pub fn affordability(&self, population: f64, market: &Market) -> Affordability {
        let affordable = |offer: &Offer| {
            let shares = BANDS.iter().fold(0.0, |sum, &band| {
                sum + BandProfile::of(band).share
                    * BandProfile::of(band).affordability(offer.monthly_cost)
            });
            offer.capacity * clamp01(shares)
        };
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
        let spend = |homes: &mut dyn Iterator<Item = (&Home, &f64)>| {
            let (mut assigned, mut burden, mut burdened) = (0.0, 0.0, 0.0);
            for (home, residents) in homes {
                assigned += residents;
                let Some(offer) = market.offer(home.address, home.tenure) else {
                    continue;
                };
                burden += BandProfile::of(home.band).burden(offer.monthly_cost) * residents;
                if BandProfile::of(home.band).is_burdened(offer.monthly_cost) {
                    burdened += residents;
                }
            }
            let average = if assigned > 0.0 {
                burden / assigned
            } else {
                0.0
            };
            (assigned, average, burdened)
        };
        let by_band = BANDS.map(|band| {
            let mut homes = self.housed.iter().filter(|(home, _)| home.band == band);
            let (assigned_residents, average_rent_burden, cost_burdened_residents) =
                spend(&mut homes);
            let searching = self.searching.iter().filter(|(who, _)| who.band == band);
            BandAffordability {
                band,
                target_residents: targets[band as usize],
                assigned_residents,
                unplaced_residents: sum(searching.map(|(_, residents)| residents)),
                average_rent_burden,
                cost_burdened_residents,
            }
        });
        let by_building = pairs().map(|offers| {
            let address = offers[0].address;
            let mut homes = BANDS.iter().flat_map(|&band| {
                TENURES.iter().filter_map(move |&tenure| {
                    self.housed.get_key_value(&Home {
                        address,
                        band,
                        tenure,
                    })
                })
            });
            let (assigned_residents, average_rent_burden, cost_burdened_residents) =
                spend(&mut homes);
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
            by_building: by_building.collect(),
        }
    }
}

fn sum<'a>(amounts: impl Iterator<Item = &'a f64>) -> f64 {
    amounts.fold(0.0, |sum, amount| sum + amount)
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

fn home_in(offer: &Offer, band: Band) -> Home {
    Home {
        address: offer.address,
        band,
        tenure: offer.tenure,
    }
}

/// People who have to leave a home, while its building stays.
fn homeless_from(home: &Home) -> Searching {
    Searching {
        displaced: Reverse(false),
        band: home.band,
        wanted: home.tenure,
        from: None,
    }
}

/// Sorts homes by the text `building|band|tenure`, where `owner` is before `renter`.
fn by_name(home: &Home) -> (Address, Band, Reverse<Tenure>) {
    (home.address, home.band, Reverse(home.tenure))
}

/// How many of these people are in each band.
fn shares_of(population: f64) -> [f64; 3] {
    let upper = population * BandProfile::of(Band::Upper).share;
    let middle = population * BandProfile::of(Band::Middle).share;
    [f64::max(0.0, population - upper - middle), middle, upper]
}

fn newcomers(population: f64) -> Vec<(Searching, f64)> {
    if population <= NOBODY {
        return Vec::new();
    }
    let mut groups = Vec::new();
    for (band, residents) in BANDS.into_iter().zip(shares_of(population)) {
        let owners = residents * BandProfile::of(band).wants_to_own;
        let renters = f64::max(0.0, residents - owners);
        for (wanted, amount) in [(Tenure::Renter, renters), (Tenure::Owner, owners)] {
            let who = Searching {
                displaced: Reverse(false),
                band,
                wanted,
                from: None,
            };
            if amount > NOBODY {
                groups.push((who, amount));
            }
        }
    }
    groups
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
