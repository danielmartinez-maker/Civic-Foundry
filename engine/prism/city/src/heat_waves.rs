//! Spells of heat in summer. Whether and when one comes follows from the seed of the map
//! and the year, so that nothing has to be saved and forecasts are always right.

use crate::cooling_centers::RELIEF;
use prism_world::js_math::{clamp01, round};

use crate::weather::{Fate, hash_unit};

const TICKS_PER_YEAR: u64 = 600;
/// Summer, in ticks of the year.
const SUMMER: std::ops::Range<u64> = 300..450;
/// The middle of summer, when it is hottest.
pub(crate) const MIDSUMMER: u64 = 375;
/// The share of summers with a heat wave.
const FREQUENCY: f64 = 0.6;
const SHORTEST: u64 = 40;
const LONGEST: u64 = 80;
/// How much hotter it gets.
const MILDEST: f64 = 5.0;
const HOTTEST: f64 = 9.0;
/// Outside of heat waves, risks are those in one of so many degrees.
pub(crate) const USUAL: f64 = 7.0;
/// How long before it starts people know.
pub const NOTICE: u64 = 60;
/// Up to here, nobody suffers. It gets worse until the other temperature.
const BEARABLE: f64 = 30.0;
const UNBEARABLE: f64 = 42.0;
/// How much of the strain people younger than 65 feel.
const YOUNGER: f64 = 0.4;
/// How much worse it is without any power for cooling.
const NO_POWER: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeatWave {
    pub start: u64,
    /// The first tick after it.
    pub end: u64,
    /// How much hotter it is than usual, in degrees Celsius.
    pub degrees: f64,
}

/// How much those in a home suffer in the heat, or would.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeatRisk {
    pub celsius: f64,
    /// The share of those who live there who are 65 or older.
    pub seniors: f64,
    /// From 0 to 1.
    pub score: f64,
    /// The share of them who find a place in a cooling center that is open.
    pub sheltered: f64,
}

impl HeatWave {
    /// The heat wave of a year, if there is one.
    fn of_year(fate: impl Into<Fate>, year: u64) -> Option<Self> {
        let fate = fate.into();
        let roll = |what| hash_unit(fate.seed, year, what);
        if !fate.brings_weather("heat-wave", year, FREQUENCY) {
            return None;
        }
        let pick = |what, range: u64| (roll(what) * (range + 1) as f64) as u64;
        let length = SHORTEST + pick("heat-wave-length", LONGEST - SHORTEST);
        let latest = SUMMER.end - SUMMER.start - length;
        let start = SUMMER.start + pick("heat-wave-start", latest);
        let start = year * TICKS_PER_YEAR + start;
        let degrees = MILDEST + roll("heat-wave-degrees") * (HOTTEST - MILDEST);
        let degrees = degrees + fate.warmer(year);
        Some(Self {
            start,
            end: start + length,
            degrees: round(degrees * 10.0) / 10.0,
        })
    }

    /// The one that lasts now.
    pub fn at(fate: impl Into<Fate>, tick: u64) -> Option<Self> {
        let wave = Self::of_year(fate, tick / TICKS_PER_YEAR)?;
        (wave.start..wave.end).contains(&tick).then_some(wave)
    }

    /// The one that people know will come.
    pub fn coming(fate: impl Into<Fate>, tick: u64) -> Option<Self> {
        let wave = Self::of_year(fate, tick / TICKS_PER_YEAR)?;
        let known = wave.start.saturating_sub(NOTICE)..wave.start;
        known.contains(&tick).then_some(wave)
    }
}

impl HeatRisk {
    /// `power` is the share of what a home needs that it gets.
    pub(crate) fn new(celsius: f64, seniors: f64, power: f64) -> Self {
        let strain = clamp01((celsius - BEARABLE) / (UNBEARABLE - BEARABLE));
        let age = YOUNGER + (1.0 - YOUNGER) * clamp01(seniors);
        let outage = 1.0 + NO_POWER * (1.0 - clamp01(power));
        Self {
            celsius,
            seniors,
            score: clamp01(strain * age * outage),
            sheltered: 0.0,
        }
    }

    /// A share of them goes to a cooling center.
    pub(crate) fn shelter(&mut self, share: f64) {
        self.sheltered = share;
        self.score *= 1.0 - RELIEF * share;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;

    #[test]
    fn heat_waves_come_in_some_summers_and_with_notice() {
        let years = 0..200;
        let waves: Vec<_> = years
            .filter_map(|year| HeatWave::of_year(7, year))
            .collect();
        assert!((90..150).contains(&waves.len()), "{}", waves.len());
        for wave in &waves {
            let (start, end) = (wave.start % TICKS_PER_YEAR, wave.end % TICKS_PER_YEAR);
            assert!(start >= SUMMER.start && end <= SUMMER.end && start < end);
            assert!((SHORTEST..=LONGEST).contains(&(end - start)));
            assert!((MILDEST..=HOTTEST).contains(&wave.degrees));
            assert_eq!(HeatWave::at(7, wave.start), Some(*wave));
            assert_eq!(HeatWave::at(7, wave.start - 1), None);
            assert_eq!(HeatWave::at(7, wave.end), None);
            assert_eq!(HeatWave::coming(7, wave.start - NOTICE), Some(*wave));
            assert_eq!(HeatWave::coming(7, wave.start), None);
        }
        assert_ne!(HeatWave::of_year(7, 3), HeatWave::of_year(8, 3));
    }

    #[test]
    fn the_elderly_and_those_without_power_suffer_most() {
        let score = |celsius, seniors, power| HeatRisk::new(celsius, seniors, power).score;
        assert_eq!(score(BEARABLE, 1.0, 0.0), 0.0);
        assert_eq!(score(UNBEARABLE, 1.0, 1.0), 1.0);
        assert!(score(36.0, 1.0, 1.0) > score(36.0, 0.0, 1.0));
        assert!(score(36.0, 0.5, 0.2) > score(36.0, 0.5, 1.0));
        assert!(score(39.0, 0.5, 1.0) > score(36.0, 0.5, 1.0));
        assert_eq!(score(60.0, 1.0, 0.0), 1.0);
    }

    /// A city and its first heat wave.
    fn city_with_wave() -> (City, HeatWave) {
        let city = City::living().ok().unwrap();
        let seed = city.world.climate().seed;
        let wave = (0..20).find_map(|year| HeatWave::of_year(seed, year));
        (city, wave.expect("one in twenty years"))
    }

    fn run(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    #[test]
    fn a_heat_wave_takes_power_and_makes_people_ill() {
        let (mut city, wave) = city_with_wave();
        let home = city
            .households()
            .housed()
            .keys()
            .next()
            .unwrap()
            .address
            .cell;
        let usual = city
            .heat_at(home, wave.start - 1)
            .weather
            .reference_temperature;
        let hot = city.heat_at(home, wave.start).weather.reference_temperature;
        assert!(hot > usual + MILDEST - 3.0, "{usual} {hot}");

        let round = wave.start.next_multiple_of(10);
        run(&mut city, round - 10);
        assert_eq!(city.heat_wave(), None);
        assert_eq!(city.coming_heat_wave(), Some(wave));
        let sick = |city: &City| {
            let homes = city.households().housed().keys();
            let mut cells: Vec<_> = homes.map(|it| it.address.cell).collect();
            cells.dedup();
            let needs = cells.iter().filter_map(|&cell| city.needs_at(cell));
            needs.map(|it| it.healthcare).sum::<f64>()
        };
        let (before, cooling) = (sick(&city), city.cooling_at(home));
        run(&mut city, round);
        assert_eq!(city.heat_wave(), Some(wave));
        assert!(city.cooling_at(home) > cooling);
        assert!(sick(&city) > before * 1.2, "{before} {}", sick(&city));
    }

    #[test]
    fn players_can_see_who_is_at_risk_before_it_is_hot() {
        let (city, _) = city_with_wave();
        assert_eq!(city.heat_wave(), None);
        let risks = city.heat_risks();
        assert!(!risks.is_empty());
        for (cell, risk) in &risks {
            assert!(risk.celsius > BEARABLE, "{risk:?}");
            assert!(risk.score > 0.0 && risk.score <= 1.0, "{risk:?}");
            assert_eq!(city.heat_risk_at(*cell), Some(*risk));
        }
    }

    #[test]
    fn a_save_in_a_heat_wave_goes_on_the_same_way() {
        let (mut city, wave) = city_with_wave();
        run(&mut city, wave.start + 5);
        let text = |city: &City| serde_json::to_string(&city.saved()).unwrap();
        let mut loaded = City::load(text(&city).as_bytes()).ok().unwrap();
        assert_eq!(loaded.heat_wave(), Some(wave));
        run(&mut city, wave.end + 10);
        run(&mut loaded, wave.end + 10);
        assert_eq!(text(&loaded), text(&city));
    }
}
