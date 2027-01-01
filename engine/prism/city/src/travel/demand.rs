//! Who wants to travel. Every home sends out the same trips, but some households travel
//! more than others, and not everyone has a car or can walk far.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use prism_domain::js_math::round;
use prism_world::js_math::clamp01;

use crate::homes::{BANDS, Band, Tenure};
use crate::households::{HouseholdKind, Households, KINDS, arriving_shares, usual_members};
use crate::people::Ages;

/// Shares and multipliers are rounded to this part.
const PARTS: f64 = 10_000.0;
/// Share of the travelers who cannot walk far.
const REDUCED_MOBILITY: f64 = 0.06;
/// Shares of the bands where nobody has a home.
const USUAL_MIX: [f64; 3] = [0.35, 0.45, 0.2];
/// How many of a thousand people of each age cannot walk far.
const REDUCED_CHILDREN: f64 = 20.0;
const REDUCED_YOUTHS: f64 = 20.0;
const REDUCED_ADULTS: f64 = 40.0;
const REDUCED_SENIORS: f64 = 300.0;

const fn car_ownership(band: Band) -> f64 {
    match band {
        Band::Lower => 0.55,
        Band::Middle => 0.85,
        Band::Upper => 0.95,
    }
}

/// How many ticks of travel are worth as much as one unit of money.
const fn money_weight(band: Band) -> f64 {
    match band {
        Band::Lower => 8.0,
        Band::Middle => 4.0,
        Band::Upper => 2.0,
    }
}

/// The same for people of whom nothing is known.
pub(crate) const USUAL_MONEY_WEIGHT: f64 = money_weight(Band::Middle);

/// How the people of one kind of household travel. Out of a thousand.
struct Habits {
    shopping: f64,
    /// How likely they are to have no car, relative to others of their band.
    carless: f64,
}

const fn habits(kind: HouseholdKind) -> Habits {
    const fn of(shopping: f64, carless: f64) -> Habits {
        Habits { shopping, carless }
    }
    match kind {
        HouseholdKind::YoungSingle => of(250.0, 1300.0),
        HouseholdKind::Single => of(300.0, 1100.0),
        HouseholdKind::Couple => of(300.0, 850.0),
        HouseholdKind::Family => of(450.0, 750.0),
        HouseholdKind::SingleParent => of(650.0, 1050.0),
        HouseholdKind::SeniorSingle => of(200.0, 2200.0),
        HouseholdKind::SeniorCouple => of(220.0, 1800.0),
    }
}

/// What holds for a band. The lists are in the order of `KINDS`.
struct BandHabits {
    /// Trips for each person if all kinds of households are there as usual.
    shopping: f64,
    /// Share of the people who cannot walk far.
    reduced: [f64; 7],
    /// Share of the others who have a car.
    cars: [f64; 7],
    shares: [f64; 7],
}

impl BandHabits {
    /// `kept` is the share of cars that the band keeps, see `car_tax`.
    fn of(band: Band, kept: f64) -> Self {
        let shares = arriving_shares(band);
        let average = |value: &dyn Fn(usize) -> f64| {
            shares
                .iter()
                .enumerate()
                .fold(0.0, |sum, (at, share)| sum + share * value(at))
        };
        let per_person = |trips: fn(Habits) -> f64| {
            let shares = shares.iter().zip(KINDS);
            shares.fold(0.0, |sum, (share, kind)| {
                sum + share * trips(habits(kind)) / 1000.0
            })
        };
        let slow = KINDS.map(reduced_share);
        let average_slow = average(&|at| slow[at]);
        let reduced = slow.map(|share| clamp01(share * REDUCED_MOBILITY / average_slow));
        let mobile = average(&|at| 1.0 - reduced[at]);
        let carless = |at: usize| habits(KINDS[at]).carless;
        let average_carless = shares.iter().enumerate().fold(0.0, |sum, (at, share)| {
            sum + share * (1.0 - reduced[at]) * carless(at)
        }) / mobile;
        let without = 1.0 - car_ownership(band) * kept;
        Self {
            shopping: per_person(|habits| habits.shopping),
            reduced,
            cars: [0, 1, 2, 3, 4, 5, 6]
                .map(|at| clamp01(1.0 - without * carless(at) / average_carless)),
            shares,
        }
    }
}

/// Share of the people in a household who cannot walk far, before it is brought in
/// line with `REDUCED_MOBILITY`.
fn reduced_share(kind: HouseholdKind) -> f64 {
    let people = usual_members(kind);
    let Ages {
        children,
        youths,
        adults,
        seniors,
    } = people;
    let reduced = children * REDUCED_CHILDREN / 1000.0
        + youths * REDUCED_YOUTHS / 1000.0
        + adults * REDUCED_ADULTS / 1000.0
        + seniors * REDUCED_SENIORS / 1000.0;
    reduced / people.count()
}

/// The share of households with a car, by band and by kind.
pub(crate) type CarShares = [[f64; KINDS.len()]; BANDS.len()];

/// The same if each band keeps this share of its cars. Who cannot walk far keeps all.
pub(crate) fn car_shares(kept: [f64; 3]) -> CarShares {
    let mut shares = CarShares::default();
    for band in BANDS {
        let habits = BandHabits::of(band, kept[band as usize]);
        for (at, kind) in KINDS.into_iter().enumerate() {
            let reduced = habits.reduced[at];
            shares[band as usize][kind as usize] = reduced + (1.0 - reduced) * habits.cars[at];
        }
    }
    shares
}

/// People of one kind in a building.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Group {
    band: Band,
    /// The position in `KINDS`.
    kind: usize,
    people: f64,
}

/// How the people in a building travel.
#[derive(Clone, Debug, PartialEq)]
struct Building {
    /// How much more they travel than others.
    shopping: f64,
    people: f64,
    groups: Vec<Group>,
}

/// Travelers who choose in the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Segment {
    pub share: f64,
    /// See the function of the same name.
    pub money_weight: f64,
    pub has_car: bool,
    /// Cannot walk far, or cycle.
    pub is_reduced: bool,
}

/// How everybody in the city travels.
pub(crate) struct Demand {
    bands: [BandHabits; 3],
    /// By cell.
    buildings: BTreeMap<usize, Building>,
    /// Shares of the bands among the residents of a building, and of the city.
    mixes: BTreeMap<usize, [f64; 3]>,
    city_mix: [f64; 3],
    /// The share of cars that each band keeps.
    kept: [f64; 3],
}

impl Demand {
    /// Knows how people travel from these cells. In a large city that is few of all in a tick.
    /// `kept` is the share of cars that each band keeps, see `car_tax`.
    pub fn of(
        households: &Households,
        cells: impl IntoIterator<Item = usize>,
        kept: [f64; 3],
    ) -> Self {
        let cells = cells.into_iter().collect();
        let bands = BANDS.map(|it| BandHabits::of(it, kept[it as usize]));
        let (mixes, city_mix) = mixes(households, &cells);
        Self {
            buildings: buildings(households, &bands, &cells),
            bands,
            mixes,
            city_mix,
            kept,
        }
    }

    /// How much more than others the people in a building shop.
    pub(crate) fn shopping(&self, cell: usize) -> f64 {
        let building = self.buildings.get(&cell);
        building.map_or(1.0, |building| building.shopping)
    }

    /// The travelers from a building. Their shares may not add up to exactly 1.
    pub(crate) fn segments(&self, cell: usize) -> Vec<Segment> {
        let mix = self.mixes.get(&cell).unwrap_or(&self.city_mix);
        match self.buildings.get(&cell) {
            Some(building) if !self.is_usual(building, mix) => self.segments_of(building),
            _ => usual_segments(mix, self.kept),
        }
    }

    /// Whether a building has households of all kinds in their usual shares.
    fn is_usual(&self, building: &Building, mix: &[f64; 3]) -> bool {
        const TOLERANCE: f64 = 0.5 / PARTS + 1e-9;
        let people = |is_counted: &dyn Fn(&Group) -> bool| {
            let groups = building.groups.iter().filter(|group| is_counted(group));
            groups.fold(0.0, |sum, group| sum + group.people)
        };
        let is_close =
            |people: f64, share: f64| (people / building.people - share).abs() <= TOLERANCE;
        let bands = BANDS.iter().zip(mix).zip(&self.bands);
        bands.into_iter().all(|((&band, &share), habits)| {
            let in_band = people(&|group| group.band == band);
            let is_kind_usual = |kind: usize| {
                let of_kind = people(&|group| group.band == band && group.kind == kind);
                is_close(of_kind, share * habits.shares[kind])
            };
            is_close(in_band, share) && (in_band <= 0.0 || (0..KINDS.len()).all(is_kind_usual))
        })
    }

    fn segments_of(&self, building: &Building) -> Vec<Segment> {
        let mut segments = Vec::new();
        for group in &building.groups {
            let habits = &self.bands[group.band as usize];
            let share = rounded(group.people / building.people);
            let reduced = share * habits.reduced[group.kind];
            let mobile = share - reduced;
            let cars = habits.cars[group.kind];
            let mut add = |share, money_weight, has_car, is_reduced| {
                if share > 0.0 {
                    segments.push(Segment {
                        share,
                        money_weight,
                        has_car,
                        is_reduced,
                    });
                }
            };
            add(mobile * cars, money_weight(group.band), true, false);
            add(
                mobile * (1.0 - cars),
                money_weight(group.band),
                false,
                false,
            );
            add(reduced, money_weight(Band::Middle), true, true);
        }
        segments
    }
}

/// The travelers of a usual mix of households, with these shares of the bands.
fn usual_segments(mix: &[f64; 3], kept: [f64; 3]) -> Vec<Segment> {
    let mut segments = Vec::new();
    for (&band, share) in BANDS.iter().zip(mix) {
        let share = share * (1.0 - REDUCED_MOBILITY);
        if share <= 0.0 {
            continue;
        }
        let cars = car_ownership(band) * kept[band as usize];
        for (part, has_car) in [(cars, true), (1.0 - cars, false)] {
            segments.push(Segment {
                share: share * part,
                money_weight: money_weight(band),
                has_car,
                is_reduced: false,
            });
        }
    }
    segments.push(Segment {
        share: REDUCED_MOBILITY,
        money_weight: money_weight(Band::Middle),
        has_car: true,
        is_reduced: true,
    });
    segments
}

fn buildings(
    households: &Households,
    bands: &[BandHabits; 3],
    cells: &BTreeSet<usize>,
) -> BTreeMap<usize, Building> {
    /// Trips by the people in a building, and by as many of the usual kinds.
    #[derive(Default)]
    struct Trips {
        people: f64,
        shopping: f64,
        usual_shopping: f64,
        groups: Vec<Group>,
    }
    let cells = cells.iter();
    let mut groups: Vec<_> = cells.flat_map(|&cell| households.groups_at(cell)).collect();
    // Only the order within a building matters.
    groups.sort_by_key(|it| {
        let home = it.home;
        (
            home.address.cell,
            home.band,
            it.kind,
            owner_first(home.tenure),
        )
    });
    let mut all: BTreeMap<usize, Trips> = BTreeMap::new();
    for group in groups {
        let (home, kind) = (group.home, group.kind);
        let people = group.people.count();
        if people.is_nan() || people <= 0.0 {
            continue;
        }
        let usual = &bands[home.band as usize];
        let habits = habits(kind);
        let trips = all.entry(home.address.cell).or_default();
        trips.people += people;
        trips.shopping += people * habits.shopping / 1000.0;
        trips.usual_shopping += people * usual.shopping;
        let kind = KINDS.iter().position(|&other| other == kind);
        trips.groups.push(Group {
            band: home.band,
            kind: kind.expect("all kinds are there"),
            people,
        });
    }
    all.into_iter()
        .map(|(cell, trips)| {
            let building = Building {
                shopping: rounded(trips.shopping / trips.usual_shopping),
                people: trips.people,
                groups: trips.groups,
            };
            (cell, building)
        })
        .collect()
}

/// Of the buildings on these cells, and of the whole city.
fn mixes(
    households: &Households,
    cells: &BTreeSet<usize>,
) -> (BTreeMap<usize, [f64; 3]>, [f64; 3]) {
    let mixes = cells.iter().map(|&cell| {
        let mut people = [0.0; 3];
        for group in households.groups_at(cell) {
            people[group.home.band as usize] += group.people.count();
        }
        (cell, people)
    });
    let mixes = mixes.filter_map(|(cell, people)| Some((cell, mix(people)?)));
    (
        mixes.collect(),
        mix(households.in_bands()).unwrap_or(USUAL_MIX),
    )
}

/// `None` if there is nobody.
fn mix(people: [f64; 3]) -> Option<[f64; 3]> {
    let [lower, middle, upper] = people;
    let total = lower + middle + upper;
    (total > 0.0).then(|| people.map(|people| rounded(people / total)))
}

/// The game goes by the names of the tenures.
fn owner_first(tenure: Tenure) -> Reverse<Tenure> {
    Reverse(tenure)
}

fn rounded(share: f64) -> f64 {
    round(share * PARTS) / PARTS
}
