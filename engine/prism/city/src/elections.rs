//! When residents vote for or against the mayor, and what follows from it.
//!
//! The player stays mayor after a defeat, but the council then watches the money: until the
//! next election it allows no tax rates above those of election day, and no new bonds.
//! Voters can lift that, see `referendums`. So can an opponent who leads the council, see
//! `opponents`.

use prism_domain::compat::city_save::ByZone;
use prism_domain::elections::{SavedCampaign, SavedCouncilBondVote, SavedElection};
use prism_domain::households::{Band, HouseholdKind};
use prism_world::js_math::{clamp01, round};

use crate::opinion::Opinion;
use crate::opponents::{Opponent, answer, can_stand, has_topic, relief, stand};
use crate::referendums::{Referendum, Referendums, raised};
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

/// Campaigns begin in the last six months before an election.
pub const CAMPAIGN_TICKS: u64 = 300;
/// What it costs to reach each adult.
const PRICE_PER_ADULT: f64 = 40.0;
/// Prices are multiples of this.
const PRICE_STEP: f64 = 100.0;
pub const CAMPAIGN: &str = "Election campaign";

pub type Election = SavedElection;
pub type Campaign = SavedCampaign;

/// Why there can be no campaign.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CampaignRefusal {
    /// The outgoing mayor cannot campaign for an open seat.
    TermLimited,
    /// The city is too small to vote.
    NoVote,
    TooEarly,
    /// There is one already.
    Underway,
    /// Nobody can judge the city by this yet.
    NotKnown,
    InsufficientFunds,
}

/// What a campaign costs in a city with so many adults.
pub fn campaign_price(adults: f64) -> f64 {
    (adults * PRICE_PER_ADULT / PRICE_STEP).ceil() * PRICE_STEP
}

/// Whether the next election is close enough for campaigns.
pub fn is_season(tick: u64) -> bool {
    next_after(tick) - tick <= CAMPAIGN_TICKS
}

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

/// The elected council comprises nine delegates. A motion needs five yes votes.
pub const COUNCIL_SEATS: u64 = 9;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CouncilTally {
    pub mayor: u64,
    pub yes: u64,
}

impl CouncilTally {
    pub fn passed(self) -> bool {
        self.yes > COUNCIL_SEATS / 2
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CouncilRefusal {
    NotNeeded,
    AlreadyVoted,
    PendingReferendum,
    NoPoll,
}

/// Allocate the mayor's seats by the recorded election vote share (round down).
/// The mayor's delegates support the motion. Opposition yes seats reflect the
/// bond-question poll; ties between two possible seat counts round down.
fn council_tally(election: &Election, poll: SavedCouncilBondVote) -> Option<CouncilTally> {
    let votes = election.votes_for.checked_add(election.votes_against)?;
    let polled = poll.yes.checked_add(poll.no)?;
    if votes == 0 || polled == 0 || polled > poll.eligible || poll.eligible < FEWEST_ADULTS as u64 {
        return None;
    }
    let mayor =
        (u128::from(COUNCIL_SEATS) * u128::from(election.votes_for) / u128::from(votes)) as u64;
    let opposition = COUNCIL_SEATS - mayor;
    let total = u128::from(polled);
    let cross = (2 * u128::from(opposition) * u128::from(poll.yes) + total - 1) / (2 * total);
    Some(CouncilTally {
        mayor,
        yes: mayor + cross as u64,
    })
}

/// The results of the last elections.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Elections {
    charter_adopted: Option<u64>,
    results: Vec<Election>,
    /// For the next election.
    campaign: Option<Campaign>,
    /// Who stands against the mayor in it.
    opponent: Option<Opponent>,
    /// Who won the last one against the mayor and leads the council.
    leader: Option<Opponent>,
    /// Since the last election.
    referendums: Referendums,
    council_bond_vote: Option<SavedCouncilBondVote>,
}

/// The permanent charter is already in force.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CharterAlreadyAdopted;

impl Elections {
    /// Tick when the city adopted two consecutive terms, counting the current term as the first.
    pub fn charter_adopted(&self) -> Option<u64> {
        self.charter_adopted
    }

    /// One personal reelection after adoption starts the final term. A loss or open ballot
    /// seats a first-term successor. A skipped ballot does not change the office.
    pub fn open_seat_due(&self) -> bool {
        self.charter_adopted.is_some_and(|at| {
            self.results
                .last()
                .is_some_and(|it| it.tick > at && !it.open_seat && is_won(it))
        })
    }

    pub(crate) fn adopt_charter(&mut self, tick: u64) -> Result<(), CharterAlreadyAdopted> {
        if self.charter_adopted.is_some() {
            return Err(CharterAlreadyAdopted);
        }
        self.charter_adopted = Some(tick);
        Ok(())
    }

    /// Cross-check retained ballots. Only the oldest ballot of a full rolling history may
    /// have lost a predecessor that would determine the incumbent's eligibility.
    pub(crate) fn with_charter(
        mut self,
        adopted: Option<u64>,
        now: u64,
    ) -> Result<Self, InvalidElections> {
        if adopted.is_some_and(|at| at > now) {
            return Err(InvalidElections);
        }
        for (i, it) in self.results.iter().enumerate() {
            let expected = adopted
                .filter(|at| *at < it.tick)
                .map_or(Some(false), |at| {
                    if let Some(prev) = i.checked_sub(1).and_then(|j| self.results.get(j)) {
                        Some(prev.tick > at && !prev.open_seat && is_won(prev))
                    } else if self.results.len() < MOST_RESULTS || it.tick - TICKS_PER_TERM <= at {
                        Some(false)
                    } else {
                        None
                    }
                });
            if expected.is_some_and(|open| open != it.open_seat) {
                return Err(InvalidElections);
            }
        }
        self.charter_adopted = adopted;
        Ok(self)
    }
    /// `tick` and `taxes` are those of the city.
    pub(crate) fn load(
        saved: &[SavedElection],
        referendums: Vec<Referendum>,
        leader: Option<Opponent>,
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
        let mut loaded = Self {
            results,
            leader,
            ..Self::default()
        };
        let since = loaded.defeat(tick).map(|it| it.tick);
        if leader.is_some_and(|it| Some(it.tick) != since || !has_topic(&it)) {
            return Err(InvalidElections);
        }
        loaded.referendums = Referendums::load(referendums, since, tick)?;
        let limit = loaded.tax_limit(tick);
        let is_allowed = limit.is_none_or(|limit| is_within(taxes.rates(), &limit));
        is_allowed.then_some(loaded).ok_or(InvalidElections)
    }

    /// `tick` is that of the city.
    pub(crate) fn with_campaign(
        self,
        campaign: Option<Campaign>,
        opponent: Option<Opponent>,
        tick: u64,
    ) -> Result<Self, InvalidElections> {
        let is_valid = campaign.is_none_or(|it| {
            !self.open_seat_due()
                && it.tick <= tick
                && is_season(it.tick)
                && next_after(it.tick) == next_after(tick)
        });
        let is_valid = is_valid && opponent.is_none_or(|it| can_stand(&it, tick));
        let campaigning = Self {
            campaign,
            opponent,
            ..self
        };
        is_valid.then_some(campaigning).ok_or(InvalidElections)
    }

    pub fn campaign(&self) -> Option<Campaign> {
        self.campaign
    }

    /// Who stands against the mayor in the next election.
    pub fn opponent(&self) -> Option<Opponent> {
        self.opponent
    }

    /// Who leads the council until the next election, after a defeat against an opponent.
    pub fn leader(&self, tick: u64) -> Option<Opponent> {
        self.defeat(tick).and(self.leader)
    }

    /// Sees who stands against the mayor, and whether the city got better at what
    /// opponents talk about.
    pub(crate) fn review_opponents(&mut self, tick: u64, opinion: &Opinion) {
        let is_at = |it: &Opponent, level| opinion.of(it.topic).satisfaction >= level;
        if let Some(it) = &mut self.leader {
            it.is_answered |= is_at(it, relief(it));
        }
        if let Some(it) = &mut self.opponent {
            it.is_answered |= is_at(it, answer(it));
        } else {
            self.opponent = stand(tick, opinion);
        }
    }

    pub(crate) fn begin_campaign(&mut self, campaign: Campaign) {
        self.campaign = Some(campaign);
    }

    pub(crate) fn end_campaigns(&mut self) {
        self.campaign = None;
        self.opponent = None;
    }

    /// Nothing if there never was one.
    pub(crate) fn saved(&self) -> Option<Vec<SavedElection>> {
        (!self.results.is_empty()).then(|| self.results.clone())
    }

    /// Oldest first.
    pub fn results(&self) -> &[Election] {
        &self.results
    }

    /// The last election, if the mayor lost it and the council watches the money since then.
    fn defeat(&self, tick: u64) -> Option<&Election> {
        let last = self.results.last()?;
        (!is_won(last) && tick < next_after(last.tick)).then_some(last)
    }

    /// Whether the council watches the money, after a defeat.
    pub fn is_defeated(&self, tick: u64) -> bool {
        self.defeat(tick).is_some() && !self.leader.is_some_and(|it| it.is_answered)
    }

    /// The highest tax rates that the council and voters allow. `None` if it does not
    /// interfere.
    pub fn tax_limit(&self, tick: u64) -> Option<ByZone> {
        let defeat = self.defeat(tick).filter(|_| self.is_defeated(tick));
        let limit = defeat?.tax_limit?;
        Some(raised(&limit, self.referendums.points()))
    }

    pub fn allow_bonds(&self, tick: u64) -> bool {
        !self.is_defeated(tick)
            || self.referendums.allow_bonds()
            || self
                .council_bond_result(tick)
                .is_some_and(|(_, result)| result.passed())
    }

    /// The previous motion, if any, belongs to the elected term.
    pub fn council_bond_result(&self, tick: u64) -> Option<(SavedCouncilBondVote, CouncilTally)> {
        let defeat = self.defeat(tick)?;
        let vote = self.council_bond_vote?;
        Some((vote, council_tally(defeat, vote)?))
    }

    pub(crate) fn saved_council_bond_vote(&self, tick: u64) -> Option<SavedCouncilBondVote> {
        self.council_bond_result(tick).map(|(vote, _)| vote)
    }

    pub(crate) fn with_council_bond_vote(
        mut self,
        vote: Option<SavedCouncilBondVote>,
        now: u64,
    ) -> Result<Self, InvalidElections> {
        if let Some(vote) = vote {
            let valid = self.defeat(now).is_some_and(|election| {
                election.tick <= vote.tick
                    && vote.tick <= now
                    && council_tally(election, vote).is_some()
            });
            if !valid {
                return Err(InvalidElections);
            }
        }
        self.council_bond_vote = vote;
        Ok(self)
    }

    pub(crate) fn council_bond_offer(
        &self,
        tick: u64,
        poll: Option<&Opinion>,
    ) -> Result<(SavedCouncilBondVote, CouncilTally), CouncilRefusal> {
        if self.council_bond_result(tick).is_some() {
            return Err(CouncilRefusal::AlreadyVoted);
        }
        if self.allow_bonds(tick) {
            return Err(CouncilRefusal::NotNeeded);
        }
        if self
            .referendums
            .coming()
            .is_some_and(|vote| vote.question == crate::referendums::Question::Bonds)
        {
            return Err(CouncilRefusal::PendingReferendum);
        }
        let election = self.defeat(tick).ok_or(CouncilRefusal::NotNeeded)?;
        let poll = poll
            .filter(|it| it.adults >= FEWEST_ADULTS)
            .ok_or(CouncilRefusal::NoPoll)?;
        let eligible = round(poll.adults) as u64;
        let yes = (round(poll.votes_for) as u64).min(eligible);
        let no = (round(poll.votes_against) as u64).min(eligible - yes);
        let vote = SavedCouncilBondVote {
            tick,
            eligible,
            yes,
            no,
        };
        let tally = council_tally(election, vote).ok_or(CouncilRefusal::NoPoll)?;
        Ok((vote, tally))
    }

    pub(crate) fn hold_council_bond_vote(&mut self, vote: SavedCouncilBondVote) {
        self.council_bond_vote = Some(vote);
    }

    pub(crate) fn clear_council_bond_vote(&mut self) {
        self.council_bond_vote = None;
    }

    pub fn referendums(&self) -> &Referendums {
        &self.referendums
    }

    pub(crate) fn referendums_mut(&mut self) -> &mut Referendums {
        &mut self.referendums
    }

    /// Counts the votes, unless too few people live here.
    pub(crate) fn hold(&mut self, tick: u64, opinion: &Opinion, rates: &ByZone) {
        self.clear_council_bond_vote();
        self.leader = None;
        if opinion.adults < FEWEST_ADULTS {
            return;
        }
        let whole = |votes: f64| round(votes) as u64;
        let mut result = Election {
            tick,
            eligible: whole(opinion.adults),
            votes_for: whole(opinion.votes_for),
            votes_against: whole(opinion.votes_against),
            open_seat: self.open_seat_due(),
            tax_limit: None,
        };
        if !is_won(&result) {
            result.tax_limit = Some(*rates);
            self.leader = self.opponent.map(|it| Opponent {
                tick,
                satisfaction: opinion.of(it.topic).satisfaction,
                is_answered: false,
                ..it
            });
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
    use crate::opinion::{Concern, Judgment};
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
    fn council_bond_motion_uses_elected_seats_and_requires_a_majority() {
        let day = TICKS_PER_TERM;
        let mut elections = Elections::default();
        let poll = opinion(120.0, 20.0, 80.0);
        assert_eq!(
            elections.council_bond_offer(day, Some(&poll)),
            Err(CouncilRefusal::NotNeeded)
        );
        elections.hold(day, &opinion(120.0, 40.0, 60.0), &rates(0.1));
        assert_eq!(
            elections.council_bond_offer(day, None),
            Err(CouncilRefusal::NoPoll)
        );
        let (record, result) = elections.council_bond_offer(day, Some(&poll)).unwrap();
        assert_eq!(result, CouncilTally { mayor: 3, yes: 4 });
        assert!(!result.passed());
        elections.hold_council_bond_vote(record);
        assert!(!elections.allow_bonds(day));
        assert_eq!(
            elections.council_bond_offer(day + 1, Some(&poll)),
            Err(CouncilRefusal::AlreadyVoted)
        );
        assert_eq!(elections.tax_limit(day), Some(rates(0.1)));
        let mut pending = elections.clone();
        pending.clear_council_bond_vote();
        pending
            .referendums_mut()
            .call(day, crate::referendums::Question::Bonds);
        assert_eq!(
            pending.council_bond_offer(day, Some(&poll)),
            Err(CouncilRefusal::PendingReferendum)
        );
        assert!(pending.referendums().coming().is_some());
        // The next elected term can vote. At exactly 1.5 opposition seats,
        // the fractional seat is not awarded.
        elections.hold(2 * day, &opinion(120.0, 40.0, 60.0), &rates(0.1));
        let (record, tally) = elections
            .council_bond_offer(2 * day, Some(&opinion(120.0, 25.0, 75.0)))
            .unwrap();
        assert_eq!(tally, CouncilTally { mayor: 3, yes: 4 });
        assert!(!tally.passed());
        assert!(
            elections
                .clone()
                .with_council_bond_vote(
                    Some(SavedCouncilBondVote {
                        tick: 2 * day + 1,
                        ..record
                    }),
                    2 * day
                )
                .is_err()
        );
        let (record, tally) = elections
            .council_bond_offer(2 * day, Some(&opinion(120.0, 50.0, 50.0)))
            .unwrap();
        assert_eq!(tally, CouncilTally { mayor: 3, yes: 6 });
        elections.hold_council_bond_vote(record);
        assert!(elections.allow_bonds(2 * day));
        assert_eq!(elections.tax_limit(2 * day), Some(rates(0.1)));
        assert!(elections.council_bond_result(3 * day).is_none());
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
        // Residents forget petitions after they voted.
        let petitions = city.petitions().clone();
        let topics = city.topics();
        run(&mut city, TICKS_PER_TERM);
        let opinion = city
            .opinion_with(topics, &city.swings(&petitions, city.protests()))
            .city
            .unwrap();
        // Someone may be born, die or move after the vote in the same tick.
        let result = city.elections().results()[0];
        let is_near = |votes: u64, expected: f64| (votes as f64 - expected).abs() <= 5.0;
        assert!(is_near(result.votes_for, opinion.votes_for), "{result:?}");
        assert!(
            is_near(result.votes_against, opinion.votes_against),
            "{result:?}"
        );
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

    const SEASON: u64 = TICKS_PER_TERM - CAMPAIGN_TICKS;

    #[test]
    fn a_campaign_costs_money_and_changes_the_vote() {
        let mut city = living_until(SEASON);
        let usual = city.public_opinion().city.unwrap();
        let topic = Concern::Taxes;
        assert_eq!(usual.of(topic).satisfaction, 1.0);
        let promised = city.opinion_during(Some(topic)).city.unwrap();
        assert!(promised.votes_for > usual.votes_for);

        let price = campaign_price(usual.adults);
        assert!(price >= 40.0 * usual.adults && price < 40.0 * usual.adults + 100.0);
        let before = city.treasury.balance();
        assert_eq!(city.start_campaign(topic), Ok(price));
        assert_eq!(city.treasury.balance(), before - price);
        let paid = city.treasury.postings().last().unwrap();
        assert_eq!((paid.reason.as_str(), paid.amount), (CAMPAIGN, -price));
        assert_eq!(city.public_opinion().city.unwrap(), promised);

        run(&mut city, TICKS_PER_TERM - 1);
        let petitions = city.petitions().clone();
        let topics = city.topics();
        run(&mut city, TICKS_PER_TERM);
        // It is over now, so ask how it would be if it were not.
        let voted = city
            .opinion_with(topics, &city.swings(&petitions, city.protests()))
            .city
            .unwrap();
        let result = city.elections().results()[0];
        // Someone may be born, die or move after the vote in the same tick.
        let difference = result.votes_for as f64 - voted.votes_for;
        assert!(difference.abs() <= 5.0, "{difference}");
        assert_eq!(city.elections().campaign(), None);
    }

    #[test]
    fn a_campaign_that_cannot_be_changes_nothing() {
        let refused = |city: &mut City, topic, why| {
            let before = text(city);
            assert_eq!(city.start_campaign(topic), Err(why));
            assert_eq!(text(city), before);
        };
        let mut empty = City::starter().ok().unwrap();
        empty.tick = SEASON;
        refused(&mut empty, Concern::Parks, CampaignRefusal::NoVote);

        let mut city = living_until(SEASON - 1);
        refused(&mut city, Concern::Parks, CampaignRefusal::TooEarly);
        run(&mut city, SEASON);
        let cash = city.treasury.balance();
        let rest = cash - 1.0;
        city.treasury.try_debit(rest, "Test".to_owned()).unwrap();
        refused(
            &mut city,
            Concern::Parks,
            CampaignRefusal::InsufficientFunds,
        );
        city.treasury.credit(rest, "Test".to_owned());
        city.start_campaign(Concern::Parks).unwrap();
        refused(&mut city, Concern::Taxes, CampaignRefusal::Underway);
        run(&mut city, TICKS_PER_TERM);
        refused(&mut city, Concern::Taxes, CampaignRefusal::TooEarly);
    }

    #[test]
    fn a_save_keeps_the_campaign() {
        let mut city = living_until(SEASON + 20);
        assert!(!text(&city).contains("\"campaign\""));
        city.start_campaign(Concern::Schools).unwrap();
        let mut loaded = load(&text(&city)).ok().unwrap();
        assert_eq!(text(&loaded), text(&city));
        run(&mut city, TICKS_PER_TERM + 60);
        run(&mut loaded, TICKS_PER_TERM + 60);
        assert_eq!(loaded.elections(), city.elections());
        assert!(!text(&city).contains("\"campaign\""));
    }

    #[test]
    fn saves_with_impossible_campaigns_are_refused() {
        let mut city = living_until(SEASON + 20);
        city.start_campaign(Concern::Schools).unwrap();
        let save: serde_json::Value = serde_json::from_str(&text(&city)).unwrap();
        assert!(load(&save.to_string()).is_ok());
        for (field, value) in [
            ("tick", (SEASON - 1).into()),
            ("tick", (SEASON + 21).into()),
            ("tick", 0.into()),
            ("topic", serde_json::Value::from("weather")),
        ] {
            let mut save = save.clone();
            save["campaign"][field] = value;
            assert!(load(&save.to_string()).is_err(), "{field}");
        }
        // One from before the last election.
        run(&mut city, TICKS_PER_TERM);
        let mut later: serde_json::Value = serde_json::from_str(&text(&city)).unwrap();
        later["campaign"] = save["campaign"].clone();
        assert!(load(&later.to_string()).is_err());
    }
}

#[cfg(test)]
mod charter_tests {
    use super::*;
    use crate::{
        city::City,
        opinion::{Concern, Judgment},
    };

    fn voters(adults: f64, win: bool) -> Opinion {
        Opinion {
            adults,
            approval: 0.5,
            votes_for: if win { 70.0 } else { 30.0 },
            votes_against: if win { 30.0 } else { 70.0 },
            judgments: [Judgment::default(); 10],
        }
    }

    #[test]
    fn charter_applies_prospectively_and_requires_an_actual_open_ballot() {
        let rates = ByZone {
            residential: 0.1,
            commercial: 0.1,
            industrial: 0.1,
        };
        let day = TICKS_PER_TERM;
        let mut e = Elections::default();
        e.hold(day, &voters(200.0, true), &rates);
        e.adopt_charter(day).unwrap();
        assert!(!e.open_seat_due());
        e.hold(2 * day, &voters(200.0, true), &rates);
        assert!(e.open_seat_due());
        e.hold(3 * day, &voters(20.0, true), &rates);
        assert!(e.open_seat_due());
        e.hold(4 * day, &voters(200.0, false), &rates);
        assert!(e.results().last().unwrap().open_seat);
        assert_eq!(e.tax_limit(4 * day), Some(rates));
        assert!(!e.open_seat_due());
        e.hold(5 * day, &voters(200.0, false), &rates);
        assert!(!e.results().last().unwrap().open_seat);
        assert!(!e.open_seat_due());
    }

    #[test]
    fn charter_matches_truncated_histories_and_rejects_false_open_ballots() {
        let rates = ByZone {
            residential: 0.1,
            commercial: 0.1,
            industrial: 0.1,
        };
        let mut election = Elections::default();
        election.adopt_charter(0).unwrap();
        for index in 1..=24 {
            election.hold(TICKS_PER_TERM * index, &voters(200.0, true), &rates);
            assert_eq!(election.open_seat_due(), index % 2 == 1);
            assert_eq!(election.results().last().unwrap().open_seat, index % 2 == 0);
            assert!(
                election
                    .clone()
                    .with_charter(Some(0), TICKS_PER_TERM * index)
                    .is_ok()
            );
        }
        assert_eq!(election.results().len(), MOST_RESULTS);
        let now = 24 * TICKS_PER_TERM;
        assert!(election.clone().with_charter(None, now).is_err());
        election.results[3].open_seat = !election.results[3].open_seat;
        assert!(election.with_charter(Some(0), now).is_err());
    }

    #[test]
    fn charter_disallows_personal_spending_and_new_promises_on_open_seats() {
        let mut city = City::living().ok().unwrap();
        city.adopt_term_limits().unwrap();
        // Real elapsed time keeps every unrelated authority valid. Force only the first
        // ballot outcome so this test does not depend on the town's economic balance.
        while city.tick < TICKS_PER_TERM {
            city.step().unwrap();
        }
        let mut won = serde_json::to_value(city.saved()).unwrap();
        let ballot = &mut won["elections"][0];
        ballot["votesFor"] = serde_json::json!(70);
        ballot["votesAgainst"] = serde_json::json!(30);
        ballot.as_object_mut().unwrap().remove("taxLimit");
        won.as_object_mut().unwrap().remove("councilLeader");
        let mut city = City::load(&serde_json::to_vec(&won).unwrap()).unwrap();
        while city.tick < TICKS_PER_TERM * 2 - 100 {
            city.step().unwrap();
        }
        let before = serde_json::to_vec(&city.saved()).unwrap();
        assert_eq!(
            city.start_campaign(Concern::Schools),
            Err(CampaignRefusal::TermLimited)
        );
        assert_eq!(
            city.give_promise(Concern::Schools),
            Err(crate::promises::PromiseRefusal::TermLimited)
        );
        assert_eq!(serde_json::to_vec(&city.saved()).unwrap(), before);
        let mut valid: serde_json::Value = serde_json::from_slice(&before).unwrap();
        valid["campaign"] = serde_json::json!({"tick":city.tick,"topic":"schools"});
        assert!(City::load(&serde_json::to_vec(&valid).unwrap()).is_err());
    }

    #[test]
    fn charter_round_trips_and_refuses_impossible_histories() {
        let mut city = City::living().ok().unwrap();
        let old = serde_json::to_vec(&city.saved()).unwrap();
        assert!(!String::from_utf8_lossy(&old).contains("charterAdopted"));
        assert_eq!(
            old,
            serde_json::to_vec(&City::load(&old).unwrap().saved()).unwrap()
        );
        city.adopt_term_limits().unwrap();
        let data = serde_json::to_vec(&city.saved()).unwrap();
        assert!(city.adopt_term_limits().is_err());
        assert_eq!(data, serde_json::to_vec(&city.saved()).unwrap());
        let mut loaded = City::load(&data).unwrap();
        assert_eq!(loaded.elections().charter_adopted(), Some(city.tick));
        city.step().unwrap();
        loaded.step().unwrap();
        assert_eq!(
            serde_json::to_vec(&city.saved()).unwrap(),
            serde_json::to_vec(&loaded.saved()).unwrap()
        );
        let mut corrupt: serde_json::Value = serde_json::from_slice(&data).unwrap();
        corrupt["charterAdopted"] = serde_json::json!(city.tick + 1);
        assert!(City::load(&serde_json::to_vec(&corrupt).unwrap()).is_err());
    }
}
