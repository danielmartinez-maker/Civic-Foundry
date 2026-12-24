//! When residents vote for or against the mayor, and what follows from it.
//!
//! The player stays mayor after a defeat, but the council then watches the money: until the
//! next election it allows no tax rates above those of election day, and no new bonds.

use prism_domain::compat::city_save::ByZone;
use prism_domain::elections::SavedElection;
use prism_domain::households::{Band, HouseholdKind};
use prism_world::js_math::{clamp01, round};

use crate::opinion::Opinion;
use crate::taxes::Taxes;

/// Two years of twelve months.
pub const TICKS_PER_TERM: u64 = 1_200;
/// Smaller places do not vote.
pub const FEWEST_ADULTS: f64 = 100.0;
/// Older results are forgotten.
pub const MOST_RESULTS: usize = 10;
/// The share of adults without a home who vote.
pub const HOMELESS_TURNOUT: f64 = 0.2;
/// How many more vote if all of them agree.
const FEELING: f64 = 0.25;

pub type Election = SavedElection;

/// Saved elections that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidElections;

/// The share of people of a kind who vote if this share of them approves of the city. Those
/// who agree with each other feel strongly.
pub fn turnout(band: Band, kind: HouseholdKind, approval: f64) -> f64 {
    let usual = match kind {
        HouseholdKind::YoungSingle => 0.3,
        HouseholdKind::SeniorCouple | HouseholdKind::SeniorSingle => 0.6,
        _ => 0.45,
    };
    let by_band = match band {
        Band::Lower => -0.05,
        Band::Middle => 0.0,
        Band::Upper => 0.05,
    };
    clamp01(usual + by_band + FEELING * (2.0 * approval - 1.0).abs())
}

/// The next day of an election after a tick.
pub fn next_after(tick: u64) -> u64 {
    (tick / TICKS_PER_TERM + 1) * TICKS_PER_TERM
}

/// Whether the mayor won. With as many votes for as against, nothing changes.
pub fn is_won(election: &Election) -> bool {
    election.votes_for >= election.votes_against
}

/// The results of the last elections.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Elections {
    results: Vec<Election>,
}

impl Elections {
    /// `tick` and `taxes` are those of the city.
    pub(crate) fn load(
        saved: &[SavedElection],
        tick: u64,
        taxes: &Taxes,
    ) -> Result<Self, InvalidElections> {
        if saved.len() > MOST_RESULTS {
            return Err(InvalidElections);
        }
        let mut last = 0;
        for it in saved {
            let votes = it.votes_for.checked_add(it.votes_against);
            let is_valid = it.tick > last
                && it.tick <= tick
                && it.tick.is_multiple_of(TICKS_PER_TERM)
                && it.eligible >= FEWEST_ADULTS as u64
                && votes.is_some_and(|votes| votes <= it.eligible)
                && it.tax_limit.is_none() == is_won(it)
                && it.tax_limit.is_none_or(|limit| Taxes::new(limit).is_ok());
            if !is_valid {
                return Err(InvalidElections);
            }
            last = it.tick;
        }
        let results = saved.to_vec();
        let loaded = Self { results };
        let limit = loaded.tax_limit(tick);
        let is_allowed = limit.is_none_or(|limit| is_within(taxes.rates(), &limit));
        is_allowed.then_some(loaded).ok_or(InvalidElections)
    }

    /// Nothing if there never was one.
    pub(crate) fn saved(&self) -> Option<Vec<SavedElection>> {
        (!self.results.is_empty()).then(|| self.results.clone())
    }

    /// Oldest first.
    pub fn results(&self) -> &[Election] {
        &self.results
    }

    /// The highest tax rates that the council allows. `None` if it does not interfere.
    pub fn tax_limit(&self, tick: u64) -> Option<ByZone> {
        let last = self.results.last()?;
        last.tax_limit.filter(|_| tick < next_after(last.tick))
    }

    /// Counts the votes, unless too few people live here.
    pub(crate) fn hold(&mut self, tick: u64, opinion: &Opinion, rates: &ByZone) {
        if opinion.adults < FEWEST_ADULTS {
            return;
        }
        let whole = |votes: f64| round(votes) as u64;
        let mut result = Election {
            tick,
            eligible: whole(opinion.adults),
            votes_for: whole(opinion.votes_for),
            votes_against: whole(opinion.votes_against),
            tax_limit: None,
        };
        if !is_won(&result) {
            result.tax_limit = Some(*rates);
        }
        if self.results.len() == MOST_RESULTS {
            self.results.remove(0);
        }
        self.results.push(result);
    }
}

/// Whether no rate is above the limit.
pub(crate) fn is_within(rates: &ByZone, limit: &ByZone) -> bool {
    rates.residential <= limit.residential
        && rates.commercial <= limit.commercial
        && rates.industrial <= limit.industrial
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bonds::BondRefusal;
    use crate::city::City;
    use crate::opinion::Judgment;
    use crate::taxes::TaxRefusal;

    fn rates(rate: f64) -> ByZone {
        ByZone {
            residential: rate,
            commercial: rate,
            industrial: rate,
        }
    }

    fn opinion(adults: f64, votes_for: f64, votes_against: f64) -> Opinion {
        Opinion {
            adults,
            approval: 0.5,
            votes_for,
            votes_against,
            judgments: [Judgment::default(); 10],
        }
    }

    fn living_until(tick: u64) -> City {
        let mut city = City::living().ok().unwrap();
        run(&mut city, tick);
        city
    }

    fn run(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn text(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    fn load(text: &str) -> Result<City, crate::city::CityError> {
        City::load(text.as_bytes())
    }

    #[test]
    fn those_who_feel_strongly_vote_more() {
        let of = |kind, approval| turnout(Band::Middle, kind, approval);
        assert_eq!(of(HouseholdKind::Couple, 0.5), 0.45);
        assert_eq!(
            of(HouseholdKind::Couple, 0.0),
            of(HouseholdKind::Couple, 1.0)
        );
        assert!(of(HouseholdKind::Couple, 1.0) > of(HouseholdKind::Couple, 0.5));
        assert!(of(HouseholdKind::SeniorSingle, 0.5) > of(HouseholdKind::YoungSingle, 0.5));
    }

    #[test]
    fn a_defeat_brings_in_the_council_until_the_next_election() {
        let mut elections = Elections::default();
        let day = TICKS_PER_TERM;
        elections.hold(day, &opinion(200.0, 40.4, 60.6), &rates(0.1));
        let result = elections.results()[0];
        assert_eq!((result.votes_for, result.votes_against), (40, 61));
        assert_eq!((result.tick, result.eligible), (day, 200));
        assert!(!is_won(&result));
        assert_eq!(elections.tax_limit(day), Some(rates(0.1)));
        assert_eq!(elections.tax_limit(2 * day - 1), Some(rates(0.1)));
        assert_eq!(elections.tax_limit(2 * day), None);
        elections.hold(2 * day, &opinion(200.0, 50.0, 50.0), &rates(0.1));
        assert!(is_won(&elections.results()[1]));
        assert_eq!(elections.tax_limit(2 * day), None);
    }

    #[test]
    fn small_places_do_not_vote_and_old_results_are_forgotten() {
        let mut elections = Elections::default();
        elections.hold(TICKS_PER_TERM, &opinion(99.9, 10.0, 50.0), &rates(0.1));
        assert!(elections.results().is_empty());
        for term in 1..=12 {
            elections.hold(
                term * TICKS_PER_TERM,
                &opinion(500.0, 200.0, 50.0),
                &rates(0.1),
            );
        }
        assert_eq!(elections.results().len(), MOST_RESULTS);
        assert_eq!(elections.results()[0].tick, 3 * TICKS_PER_TERM);
    }

    #[test]
    fn residents_vote_on_the_day_and_not_before() {
        let mut city = living_until(TICKS_PER_TERM - 1);
        assert!(city.elections().results().is_empty());
        assert!(!text(&city).contains("\"elections\""));
        run(&mut city, TICKS_PER_TERM);
        let opinion = city.public_opinion().city.unwrap();
        let result = city.elections().results()[0];
        assert_eq!(result.votes_for, round(opinion.votes_for) as u64);
        assert_eq!(result.votes_against, round(opinion.votes_against) as u64);
        assert!(result.votes_for + result.votes_against < result.eligible);
        run(&mut city, 2 * TICKS_PER_TERM);
        assert_eq!(city.elections().results().len(), 2);
    }

    /// Everyone is angry about the highest taxes.
    fn defeated() -> City {
        let mut city = living_until(TICKS_PER_TERM - 10);
        city.set_taxes(rates(0.25)).unwrap();
        run(&mut city, TICKS_PER_TERM - 1);
        city.set_taxes(rates(0.2)).unwrap();
        run(&mut city, TICKS_PER_TERM);
        assert!(!is_won(&city.elections().results()[0]));
        city
    }

    #[test]
    fn the_council_refuses_higher_taxes_and_bonds() {
        let mut city = defeated();
        let before = text(&city);
        assert_eq!(city.set_taxes(rates(0.21)), Err(TaxRefusal::Council));
        assert_eq!(city.set_taxes(rates(f64::NAN)), Err(TaxRefusal::Rate));
        assert_eq!(city.issue_bond(10_000.0, 24), Err(BondRefusal::Council));
        assert_eq!(text(&city), before);
        // Lower rates are fine, and so is going back.
        city.set_taxes(rates(0.0)).unwrap();
        city.set_taxes(rates(0.2)).unwrap();
        city.tick = 2 * TICKS_PER_TERM;
        assert_eq!(city.set_taxes(rates(0.21)), Ok(()));
    }

    #[test]
    fn a_save_changes_no_election() {
        let mut city = living_until(TICKS_PER_TERM - 7);
        let mut loaded = load(&text(&city)).ok().unwrap();
        run(&mut city, TICKS_PER_TERM);
        run(&mut loaded, TICKS_PER_TERM);
        assert_eq!(city.elections().results().len(), 1);
        assert_eq!(loaded.elections(), city.elections());
        let again = load(&text(&city)).ok().unwrap();
        assert_eq!(again.elections(), city.elections());
        assert_eq!(text(&again), text(&city));
    }

    #[test]
    fn saves_with_impossible_elections_are_refused() {
        let city = defeated();
        let save: serde_json::Value = serde_json::from_str(&text(&city)).unwrap();
        assert!(load(&save.to_string()).is_ok());
        let is_refused = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut save = save.clone();
            change(&mut save);
            load(&save.to_string()).is_err()
        };
        for (field, value) in [
            ("tick", 1_201),
            ("tick", 0),
            ("tick", 2_400),
            ("eligible", 99),
            ("votesFor", 1_000_000),
            ("votesAgainst", 0),
        ] {
            assert!(
                is_refused(&|save| save["elections"][0][field] = value.into()),
                "{field}: {value}"
            );
        }
        assert!(is_refused(&|save| {
            save["elections"][0]["taxLimit"]["residential"] = 0.5.into();
        }));
        // Rates that the council did not allow.
        assert!(is_refused(&|save| {
            save["elections"][0]["taxLimit"]["residential"] = 0.1.into();
        }));
        assert!(is_refused(&|save| {
            save["elections"][0]
                .as_object_mut()
                .unwrap()
                .remove("taxLimit");
        }));
        assert!(is_refused(&|save| {
            let again = save["elections"][0].clone();
            save["elections"].as_array_mut().unwrap().push(again);
        }));
    }
}
