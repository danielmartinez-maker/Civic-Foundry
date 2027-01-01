//! Flu that comes in some winters and spreads between homes, workplaces and schools.
//! Whether and when it comes follows from the seed of the map and the year. Who is ill or
//! immune is saved.

use crate::Invalid;
use std::collections::BTreeMap;
use std::ops::Range;

use prism_domain::flu::{Distance, SavedFlu, SavedOutbreak};
use prism_world::js_math::clamp01;
use prism_world::world::World;

use crate::weather::{Fate, hash_unit};

const TICKS_PER_YEAR: u64 = 600;
const TICKS_PER_ROUND: u64 = 10;
const WINTER: Range<u64> = 0..150;
/// Immunity is gone in summer, as the next flu is another one.
const SUMMER: Range<u64> = 300..450;
/// The share of winters with flu.
const FREQUENCY: f64 = 0.7;
/// When it comes, in ticks of the year.
const ARRIVAL: Range<u64> = 10..60;
/// How long before that people know, without a laboratory and with one.
pub const NOTICE: u64 = 120;
pub const EARLY_NOTICE: u64 = 180;

/// The share of buildings that it comes to first, and of those there who fall ill.
const FIRST_BUILDINGS: f64 = 0.15;
const FIRST_SICK: f64 = 0.1;

// How many of those who are neither ill nor immune fall ill in a round in winter if
// everyone they meet in a place is ill.
const AT_HOME: f64 = 0.35;
const AT_WORK: f64 = 0.3;
const AT_SCHOOL: f64 = 0.5;
const ELSEWHERE: f64 = 0.1;
/// How much of that is left outside of winter.
const WARM: f64 = 0.4;
/// The share of the sick who recover in a round.
const RECOVERY: f64 = 0.4;
/// Fewer than this are nobody.
const NOBODY: f64 = 1e-4;

/// The share of those a clinic reaches that is vaccinated in a round.
const VACCINATED: f64 = 0.05;
/// The same if a laboratory tells clinics where to go first.
const VACCINATED_EARLY: f64 = 0.08;
/// More than this do not want to be, or are already immune.
const MOST_VACCINATED: f64 = 0.6;
pub const COST_PER_DOSE: f64 = 5.0;

/// Schools and workplaces close while at least this share of the residents is ill.
pub const CLOSES_AT: f64 = 0.02;
/// The same with a laboratory, which finds the flu earlier.
pub const CLOSES_EARLY_AT: f64 = 0.01;
/// What a laboratory costs each month.
pub const LABORATORY_PRICE: f64 = 800.0;
/// What an agreement with the other cities costs each month.
pub const AGREEMENT_PRICE: f64 = 300.0;
/// How much earlier people know of the flu with it.
pub const WARNING: u64 = 30;
/// How many of the usual first buildings the flu reaches, as travelers who are ill stay at home.
pub const FIRST_WITH_WARNING: f64 = 0.4;
/// How much of the usual risk is left at a closed school, as pupils still meet.
const AT_CLOSED_SCHOOL: f64 = 0.1;
/// How much is left at work and elsewhere if people keep their distance.
const AT_DISTANT_WORK: f64 = 0.4;
const ELSEWHERE_DISTANT: f64 = 0.6;
/// The same if few people may be in shops and parks.
const ELSEWHERE_FEWER: f64 = 0.5;
/// The share of what people want to buy that shops sell with fewer guests.
pub const SOLD_TO_FEWER: f64 = 0.75;
/// What parks without playgrounds and courts are still worth.
pub(crate) const PARKS_LEFT: f64 = 0.5;
/// For so many pupils who stay at home, a worker does too.
const PUPILS_PER_PARENT: f64 = 4.0;
/// The share of the work that nobody can do from home.
const WORK_LOST: f64 = 0.15;

/// Shares of those who live in a building. The others can still fall ill.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outbreak {
    pub sick: f64,
    pub immune: f64,
}

/// Those who live in a building, and what the flu needs to know about them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Household {
    pub cell: usize,
    pub people: f64,
    pub workers: f64,
    pub pupils: f64,
    /// How well healthcare reaches them, from 0 to 1.
    pub care: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flu {
    vaccinating: bool,
    laboratory: bool,
    agreement: bool,
    distance: Distance,
    fewer_guests: bool,
    owed: f64,
    /// By cell. Those that are not there have nobody who is ill or immune.
    buildings: BTreeMap<usize, Outbreak>,
}

/// How the city does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FluReport {
    /// People.
    pub people: f64,
    pub workers: f64,
    pub pupils: f64,
    pub sick: f64,
    pub immune: f64,
    /// Shares of the workers and pupils who are ill.
    pub sick_workers: f64,
    pub sick_pupils: f64,
}

/// When flu comes in the winter that starts a year. It spares the first one, in which
/// cities are founded.
fn arrival(fate: Fate, year: u64) -> Option<u64> {
    if year == 0 || !fate.brings("flu", year, FREQUENCY) {
        return None;
    }
    let days = (ARRIVAL.end - ARRIVAL.start) as f64;
    let offset = (hash_unit(fate.seed, year, "flu-arrival") * days) as u64;
    Some(year * TICKS_PER_YEAR + ARRIVAL.start + offset)
}

/// Whether the flu comes in the round that ends at a tick.
fn arrives(fate: Fate, tick: u64) -> bool {
    let came = arrival(fate, tick / TICKS_PER_YEAR);
    came.is_some_and(|came| came <= tick && came + TICKS_PER_ROUND > tick)
}

/// When the flu comes that people know of with this notice. It has not come yet.
pub fn coming(fate: impl Into<Fate>, tick: u64, notice: u64) -> Option<u64> {
    let fate = fate.into();
    let year = tick / TICKS_PER_YEAR;
    let next = [year, year + 1]
        .into_iter()
        .filter_map(|it| arrival(fate, it));
    let mut next = next.filter(|&it| it > tick && it - tick <= notice);
    next.next()
}

/// Whether people get vaccinations now: in autumn and winter.
pub fn is_season(tick: u64) -> bool {
    let day = tick % TICKS_PER_YEAR;
    day >= SUMMER.end || WINTER.contains(&day)
}

impl Flu {
    pub(crate) fn load(saved: Option<SavedFlu>, world: &World) -> Result<Self, Invalid> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        if !saved.owed.is_finite() || saved.owed < 0.0 {
            return Err(Invalid("flu"));
        }
        let mut buildings = BTreeMap::new();
        for SavedOutbreak { x, y, sick, immune } in saved.buildings {
            let is_share = |value: f64| (0.0..=1.0).contains(&value);
            if !is_share(sick) || !is_share(immune) || sick + immune > 1.0 + 1e-9 {
                return Err(Invalid("flu"));
            }
            let cell = world.buildable_cell(x, y).ok_or(Invalid("flu"))?;
            if buildings.insert(cell, Outbreak { sick, immune }).is_some() {
                return Err(Invalid("flu"));
            }
        }
        Ok(Self {
            vaccinating: saved.vaccinating,
            laboratory: saved.laboratory,
            agreement: saved.agreement,
            distance: saved.distance,
            fewer_guests: saved.fewer_guests,
            owed: saved.owed,
            buildings,
        })
    }

    pub(crate) fn saved(&self, width: usize) -> Option<SavedFlu> {
        if *self == Self::default() {
            return None;
        }
        let buildings = self.buildings.iter().map(|(&cell, it)| SavedOutbreak {
            x: (cell % width) as f64,
            y: (cell / width) as f64,
            sick: it.sick,
            immune: it.immune,
        });
        Some(SavedFlu {
            vaccinating: self.vaccinating,
            laboratory: self.laboratory,
            agreement: self.agreement,
            distance: self.distance,
            fewer_guests: self.fewer_guests,
            owed: self.owed,
            buildings: buildings.collect(),
        })
    }

    pub fn is_vaccinating(&self) -> bool {
        self.vaccinating
    }

    pub(crate) fn set_vaccinating(&mut self, vaccinating: bool) {
        self.vaccinating = vaccinating;
    }

    /// Whether a laboratory looks for the flu.
    pub fn has_laboratory(&self) -> bool {
        self.laboratory
    }

    pub(crate) fn run_laboratory(&mut self, runs: bool) {
        self.laboratory = runs;
    }

    /// What the laboratory costs each month.
    pub(crate) fn laboratory_cost(&self) -> f64 {
        if self.laboratory {
            LABORATORY_PRICE
        } else {
            0.0
        }
    }

    /// Whether the cities of the region warn each other.
    pub fn has_agreement(&self) -> bool {
        self.agreement
    }

    pub(crate) fn agree(&mut self, is_agreed: bool) {
        self.agreement = is_agreed;
    }

    /// What the agreement costs each month.
    pub(crate) fn agreement_cost(&self) -> f64 {
        if self.agreement { AGREEMENT_PRICE } else { 0.0 }
    }

    /// How long before the flu comes people know of it.
    pub fn notice(&self) -> u64 {
        let usual = if self.laboratory {
            EARLY_NOTICE
        } else {
            NOTICE
        };
        usual + if self.agreement { WARNING } else { 0 }
    }

    /// The share of residents who are ill from which on things close.
    pub fn closes_at(&self) -> f64 {
        if self.laboratory {
            CLOSES_EARLY_AT
        } else {
            CLOSES_AT
        }
    }

    /// What closes while many are ill.
    pub fn distance(&self) -> Distance {
        self.distance
    }

    pub(crate) fn keep_distance(&mut self, distance: Distance) {
        self.distance = distance;
    }

    /// Whether shops and parks may have few guests while many are ill.
    pub fn allows_fewer_guests(&self) -> bool {
        self.fewer_guests
    }

    pub(crate) fn limit_guests(&mut self, limited: bool) {
        self.fewer_guests = limited;
    }

    /// Whether so many are ill that the rules hold.
    fn is_severe(&self, report: &FluReport) -> bool {
        report.sick > 0.0 && report.sick >= self.closes_at() * report.people
    }

    /// Whether shops and parks may have few guests now.
    pub(crate) fn limits_guests(&self, report: &FluReport) -> bool {
        self.fewer_guests && self.is_severe(report)
    }

    /// What is closed now, with these many who are ill.
    pub(crate) fn closed(&self, report: &FluReport) -> Distance {
        if self.is_severe(report) {
            self.distance
        } else {
            Distance::None
        }
    }

    /// The share of the work that is not done because of what is closed.
    pub(crate) fn lost_work(&self, report: &FluReport) -> f64 {
        let closed = self.closed(report);
        if closed == Distance::None || report.workers <= 0.0 {
            return 0.0;
        }
        let parents = clamp01(report.pupils / PUPILS_PER_PARENT / report.workers);
        if closed == Distance::Schools {
            parents
        } else {
            // Those who work at home can look after their children.
            f64::max(parents, WORK_LOST)
        }
    }

    /// Whether anyone is ill.
    pub fn is_there(&self) -> bool {
        self.buildings.values().any(|it| it.sick > 0.0)
    }

    /// What the treasury has not paid yet.
    pub fn owed(&self) -> f64 {
        self.owed
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.owed)
    }

    pub fn at(&self, cell: usize) -> Outbreak {
        self.buildings.get(&cell).copied().unwrap_or_default()
    }

    pub(crate) fn report(&self, homes: &[Household]) -> FluReport {
        let mut report = FluReport::default();
        for home in homes {
            let Outbreak { sick, immune } = self.at(home.cell);
            report.sick += home.people * sick;
            report.immune += home.people * immune;
            report.sick_workers += home.workers * sick;
            report.sick_pupils += home.pupils * sick;
            report.people += home.people;
            report.workers += home.workers;
            report.pupils += home.pupils;
        }
        if report.workers > 0.0 {
            report.sick_workers /= report.workers;
        }
        if report.pupils > 0.0 {
            report.sick_pupils /= report.pupils;
        }
        report
    }

    /// Whether `advance` looks at homes at all in this tick. That is seldom so in years without
    /// flu, and it takes long to list them.
    pub(crate) fn asks_about_homes(&self, fate: impl Into<Fate>, tick: u64) -> bool {
        !SUMMER.contains(&(tick % TICKS_PER_YEAR))
            && (!self.buildings.is_empty()
                || arrives(fate.into(), tick)
                || self.vaccinating && is_season(tick))
    }

    /// A round of ten ticks that ends at a tick. `homes` are in the order of their cells.
    pub(crate) fn advance(&mut self, fate: impl Into<Fate>, tick: u64, homes: &[Household]) {
        let fate = fate.into();
        let day = tick % TICKS_PER_YEAR;
        if SUMMER.contains(&day) {
            self.buildings.clear();
            return;
        }
        // Those who moved away took it with them.
        self.buildings
            .retain(|cell, _| homes.binary_search_by_key(cell, |it| it.cell).is_ok());
        if self.is_there() {
            self.spread(if WINTER.contains(&day) { 1.0 } else { WARM }, homes);
        }
        if arrives(fate, tick) {
            self.arrive(fate.seed, tick, homes);
        }
        if self.vaccinating && is_season(tick) {
            self.vaccinate(homes);
        }
    }

    /// Some recover, and others fall ill where they live, work or learn.
    fn spread(&mut self, season: f64, homes: &[Household]) {
        let report = self.report(homes);
        let [at_school, at_work, elsewhere] = match self.closed(&report) {
            Distance::None => [AT_SCHOOL, AT_WORK, ELSEWHERE],
            Distance::Schools => [AT_SCHOOL * AT_CLOSED_SCHOOL, AT_WORK, ELSEWHERE],
            Distance::SchoolsAndWork => [
                AT_SCHOOL * AT_CLOSED_SCHOOL,
                AT_WORK * AT_DISTANT_WORK,
                ELSEWHERE * ELSEWHERE_DISTANT,
            ],
        };
        let all: f64 = homes.iter().map(|it| it.people).sum();
        let elsewhere = if self.limits_guests(&report) {
            elsewhere * ELSEWHERE_FEWER
        } else {
            elsewhere
        };
        for home in homes {
            let Outbreak { sick, immune } = self.at(home.cell);
            let risk = AT_HOME * sick
                + at_work * report.sick_workers * home.workers / home.people
                + at_school * report.sick_pupils * home.pupils / home.people
                + elsewhere * report.sick / all;
            let healthy = f64::max(0.0, 1.0 - sick - immune);
            let infected = healthy * clamp01(risk * season);
            let recovered = sick * RECOVERY;
            let left = sick - recovered + infected;
            let (sick, recovered) = if left < NOBODY {
                (0.0, recovered + left)
            } else {
                (left, recovered)
            };
            self.set(home.cell, sick, immune + recovered);
        }
    }

    /// The first few fall ill, in some buildings and at least in one.
    fn arrive(&mut self, seed: u32, tick: u64, homes: &[Household]) {
        let roll = |home: &Household| hash_unit(seed, tick, &format!("flu-{}", home.cell));
        let buildings = if self.agreement {
            FIRST_BUILDINGS * FIRST_WITH_WARNING
        } else {
            FIRST_BUILDINGS
        };
        let first = homes.iter().min_by(|a, b| roll(a).total_cmp(&roll(b)));
        let first = first.map(|it| it.cell);
        for home in homes {
            if Some(home.cell) == first || roll(home) < buildings {
                let Outbreak { sick, immune } = self.at(home.cell);
                let healthy = f64::max(0.0, 1.0 - sick - immune);
                self.set(home.cell, sick + healthy * FIRST_SICK, immune);
            }
        }
    }

    fn vaccinate(&mut self, homes: &[Household]) {
        let speed = if self.laboratory {
            VACCINATED_EARLY
        } else {
            VACCINATED
        };
        for home in homes {
            let Outbreak { sick, immune } = self.at(home.cell);
            let left = f64::min(MOST_VACCINATED - immune, 1.0 - sick - immune);
            let share = f64::min(speed * clamp01(home.care), left);
            if share > 0.0 {
                self.owed += share * home.people * COST_PER_DOSE;
                self.set(home.cell, sick, immune + share);
            }
        }
    }

    fn set(&mut self, cell: usize, sick: f64, immune: f64) {
        if sick > 0.0 || immune > 0.0 {
            let immune = f64::min(immune, 1.0 - sick);
            self.buildings.insert(cell, Outbreak { sick, immune });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, CityError};

    fn town() -> Vec<Household> {
        let home = |cell| Household {
            cell,
            people: 10.0,
            workers: 5.0,
            pupils: 3.0,
            care: 1.0,
        };
        (0..100).map(home).collect()
    }

    /// The first winter with flu.
    fn first(seed: u32) -> u64 {
        let year = (1..50).find(|&year| arrival(seed.into(), year).is_some());
        arrival(seed.into(), year.unwrap()).unwrap()
    }

    /// The most who are ill at once, and all who are immune just before summer.
    fn winter(flu: &mut Flu, homes: &[Household], from: u64) -> (f64, f64) {
        let start = first(7) / 10 * 10;
        let mut most = 0.0;
        for tick in (start - from..start / TICKS_PER_YEAR * TICKS_PER_YEAR + 300).step_by(10) {
            flu.advance(7, tick, homes);
            for home in homes {
                let Outbreak { sick, immune } = flu.at(home.cell);
                assert!(sick >= 0.0 && immune >= 0.0 && sick + immune <= 1.0 + 1e-9);
            }
            most = f64::max(most, flu.report(homes).sick);
        }
        (most, flu.report(homes).immune)
    }

    #[test]
    fn flu_comes_in_some_winters_and_with_notice() {
        let days: Vec<_> = (1..200)
            .filter_map(|year| arrival(7.into(), year))
            .collect();
        assert!((110..170).contains(&days.len()), "{}", days.len());
        assert_eq!(arrival(7.into(), 0), None);
        for day in days {
            assert!(ARRIVAL.contains(&(day % TICKS_PER_YEAR)));
            assert_eq!(coming(7, day - NOTICE, NOTICE), Some(day));
            assert_eq!(coming(7, day - 1, NOTICE), Some(day));
            assert_eq!(coming(7, day, NOTICE), None);
            assert_eq!(coming(7, day - NOTICE - 1, NOTICE), None);
            assert_eq!(coming(7, day - EARLY_NOTICE, EARLY_NOTICE), Some(day));
            assert!(is_season(day - NOTICE) && is_season(day));
        }
        assert!(!is_season(300) && is_season(450) && !is_season(150));
    }

    #[test]
    fn without_asking_about_homes_nothing_would_have_happened() {
        let homes = town();
        for is_vaccinating in [false, true] {
            let mut flu = Flu::default();
            flu.set_vaccinating(is_vaccinating);
            let (mut asked, mut rounds) = (0, 0);
            for tick in (0..first(7) + 2 * TICKS_PER_YEAR).step_by(TICKS_PER_ROUND as usize) {
                rounds += 1;
                let asks = flu.asks_about_homes(7, tick);
                let mut other = flu.clone();
                flu.advance(7, tick, &homes);
                if asks {
                    asked += 1;
                } else {
                    other.advance(7, tick, &[]);
                    assert_eq!(flu, other, "tick {tick}");
                }
            }
            assert!(asked > 0 && asked < rounds, "{asked} of {rounds}");
        }
    }

    #[test]
    fn it_spreads_and_passes_and_leaves_people_immune() {
        let homes = town();
        let mut flu = Flu::default();
        let (most, immune) = winter(&mut flu, &homes, 0);
        assert!(most > 100.0, "{most}");
        assert!((500.0..900.0).contains(&immune), "{immune}");
        assert!(flu.report(&homes).sick < 20.0);
        // In summer all of that is forgotten.
        flu.advance(7, first(7) / 600 * 600 + 300, &homes);
        assert_eq!(flu, Flu::default());
    }

    #[test]
    fn distance_stops_it_and_costs_work() {
        let homes = town();
        let rules = [Distance::None, Distance::Schools, Distance::SchoolsAndWork];
        let [none, schools, both] = rules.map(|distance| {
            let mut flu = Flu::default();
            flu.keep_distance(distance);
            winter(&mut flu, &homes, 0)
        });
        assert!(schools.0 < none.0 && both.0 < schools.0 / 1.5);
        assert!(both.1 < schools.1 && schools.1 < none.1);
        let lost = rules.map(|distance| {
            let mut flu = Flu::default();
            flu.keep_distance(distance);
            let calm = flu.report(&homes);
            assert_eq!(flu.lost_work(&calm), 0.0);
            flu.set(0, 1.0, 0.0);
            assert_eq!(flu.closed(&flu.report(&homes)), Distance::None);
            flu.set(1, 1.0, 0.0);
            flu.lost_work(&flu.report(&homes))
        });
        assert_eq!(lost, [0.0, 0.15, 0.15]);
    }

    #[test]
    fn vaccinations_stop_it_and_cost_money() {
        let homes = town();
        let ill = |vaccinating| {
            let mut flu = Flu::default();
            flu.set_vaccinating(vaccinating);
            let (most, _) = winter(&mut flu, &homes, 100);
            (most, flu.owed())
        };
        let ((without, free), (with, cost)) = (ill(false), ill(true));
        assert!(with < without / 2.0, "{with} {without}");
        assert_eq!(free, 0.0);
        assert!((500.0..=3_000.0).contains(&cost), "{cost}");
        // Where no clinic is near, nobody gets any.
        let mut far = homes.clone();
        far.iter_mut().for_each(|it| it.care = 0.0);
        let mut flu = Flu::default();
        flu.set_vaccinating(true);
        winter(&mut flu, &far, 100);
        assert_eq!(flu.owed(), 0.0);
    }

    /// A city on the day after flu came.
    fn sick_city() -> City {
        let mut city = City::living().ok().unwrap();
        while city.flu_report().sick == 0.0 {
            city.step().unwrap();
            assert!(city.tick < 5_000, "it never came");
        }
        city
    }

    #[test]
    fn the_sick_need_care_and_cannot_work() {
        let mut city = sick_city();
        for _ in 0..30 {
            city.step().unwrap();
        }
        let report = city.flu_report();
        assert!(
            report.sick > 5.0 && report.sick_workers > 0.02,
            "{report:?}"
        );
        let others = 1.0 - city.long_illness().lost_work();
        assert!((city.attendance() - (1.0 - report.sick_workers) * others).abs() < 1e-9);
        let homes = city.households().housed().keys();
        let worst = homes
            .map(|it| it.address.cell)
            .max_by(|&a, &b| city.flu().at(a).sick.total_cmp(&city.flu().at(b).sick))
            .unwrap();
        // A resident usually needs a hundredth of the care that a patient does.
        let people = city.households().housed().iter();
        let people = people.filter(|(home, _)| home.address.cell == worst);
        let people: f64 = people.map(|(_, count)| count).sum();
        let needs = city.needs_at(worst).unwrap().healthcare;
        assert!(needs > people * 0.012, "{needs} {people}");
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = sick_city();
        city.offer_vaccinations(true);
        for _ in 0..25 {
            city.step().unwrap();
        }
        let text = |city: &City| serde_json::to_string(&city.saved()).unwrap();
        let mut loaded = City::load(text(&city).as_bytes()).unwrap();
        assert_eq!(loaded.flu(), city.flu());
        for _ in 0..200 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(text(&loaded), text(&city));
    }

    #[test]
    fn cities_with_impossible_flu_are_refused() {
        let mut save = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        assert!(save.get("flu").is_none());
        let home = &save["buildings"]["items"][0];
        let (x, y) = (home["x"].clone(), home["y"].clone());
        let good = serde_json::json!({ "x": x, "y": y, "sick": 0.2, "immune": 0.3 });
        let mut load = |owed: f64, buildings: Vec<&serde_json::Value>| {
            save["flu"] = serde_json::json!({
                "vaccinating": false, "owed": owed, "buildings": buildings,
            });
            City::load(save.to_string().as_bytes()).map(|_| ())
        };
        assert_eq!(load(1.0, vec![&good]), Ok(()));
        let refused = Err(CityError::Damaged("flu"));
        assert_eq!(load(-1.0, vec![&good]), refused);
        assert_eq!(load(0.0, vec![&good, &good]), refused);
        for (key, value) in [("sick", 0.8), ("immune", -0.1), ("x", 1e6)] {
            let mut bad = good.clone();
            bad[key] = value.into();
            assert_eq!(load(0.0, vec![&bad]), refused, "{key}");
        }
    }
}
