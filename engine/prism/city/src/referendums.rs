//! What the mayor asks voters after a lost election, and what their answer allows.
//!
//! Then the council forbids higher taxes and new bonds until the next election. A yes lifts
//! one of the two for as long. Everything is asked only once between two elections.

use crate::Invalid;
use prism_domain::compat::city_save::ByZone;
use prism_domain::referendums::{SavedReferendum, SavedVote};
use prism_world::js_math::round;

use crate::elections::{FEWEST_ADULTS, next_after};
use crate::opinion::Opinion;
use crate::taxes::HIGHEST_RATE;

pub use prism_domain::referendums::Question;

/// How many percentage points the mayor can ask for.
pub const POINTS: [u32; 3] = [2, 5, 10];
/// The time to prepare a vote. It is then at the end of the month.
pub const NOTICE_TICKS: u64 = 150;
const TICKS_PER_MONTH: u64 = 50;
/// What it costs to ask each adult.
const PRICE_PER_ADULT: f64 = 25.0;
/// Prices are multiples of this.
const PRICE_STEP: f64 = 100.0;
pub const REFERENDUM: &str = "Referendum";
/// What it costs to speak to each adult for a yes.
const TALK_PER_ADULT: f64 = 15.0;
/// The share of voters whom that wins for a yes.
pub const CAMPAIGN_GAIN: f64 = 0.06;
/// The share of voters whom the mayor loses until the next election if they said no to what
/// the mayor spoke for.
pub const REBUFF: f64 = 0.03;

/// How much more people say yes who miss public services.
pub(crate) const NEED: f64 = 0.75;
/// The share of voters who say no because of each percentage point.
const BURDEN_PER_POINT: f64 = 0.03;
/// The same for bonds, which later taxes pay back.
const BURDEN_OF_BONDS: f64 = 0.1;

pub type Referendum = SavedReferendum;
pub type Vote = SavedVote;

/// Why there can be no vote. Nothing changed then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferendumRefusal {
    /// The council forbids nothing.
    NotNeeded,
    /// Taxes can already be as high as they can ever be, or nobody can ask for so much.
    Points,
    /// Too few people live here.
    NoVote,
    /// Residents have not voted on another question yet.
    Underway,
    /// They have voted on this since the last election.
    Answered,
    /// The next election is before the vote.
    TooLate,
    InsufficientFunds,
}

pub fn price(adults: f64) -> f64 {
    (adults * PRICE_PER_ADULT / PRICE_STEP).ceil() * PRICE_STEP
}

/// Why the mayor cannot speak for a yes. Nothing changed then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TalkRefusal {
    /// Residents do not vote on anything soon.
    NoVote,
    /// The mayor already does.
    Underway,
    InsufficientFunds,
}

/// What it costs to speak for a yes in a city with so many adults.
pub(crate) fn talk_price(adults: f64) -> f64 {
    (adults * TALK_PER_ADULT / PRICE_STEP).ceil() * PRICE_STEP
}

/// When residents vote on what the mayor asks at a tick.
pub fn day_of(called: u64) -> u64 {
    (called + NOTICE_TICKS).next_multiple_of(TICKS_PER_MONTH)
}

pub fn has_passed(vote: &Vote) -> bool {
    vote.yes > vote.no
}

/// The share of voters who say no only because of what the question costs them.
pub(crate) fn burden(question: Question) -> f64 {
    match question {
        Question::Bonds => BURDEN_OF_BONDS,
        Question::Taxes { points } => f64::from(points) * BURDEN_PER_POINT,
    }
}

/// Whether both are about the same thing.
fn is_same(one: Question, other: Question) -> bool {
    matches!(one, Question::Bonds) == matches!(other, Question::Bonds)
}

/// Rates so many points above others, and no higher than any can be.
pub(crate) fn raised(limit: &ByZone, points: u32) -> ByZone {
    // Without rounding, 9% and 5 points are less than 14%.
    let raise = |rate: f64| round((rate + f64::from(points) / 100.0) * 1e6) / 1e6;
    let raise = |rate| f64::min(raise(rate), HIGHEST_RATE);
    ByZone {
        residential: raise(limit.residential),
        commercial: raise(limit.commercial),
        industrial: raise(limit.industrial),
    }
}

/// All since the last election.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Referendums {
    /// Oldest first. Only the last can be without a result.
    list: Vec<Referendum>,
}

impl Referendums {
    /// `since` is when the council began to forbid, and `None` if it does not. `tick` is
    /// that of the city.
    pub(crate) fn load(
        list: Vec<Referendum>,
        since: Option<u64>,
        tick: u64,
    ) -> Result<Self, Invalid> {
        let mut earliest = since;
        for (at, it) in list.iter().enumerate() {
            let day = it
                .tick
                .checked_add(2 * NOTICE_TICKS)
                .map(|_| day_of(it.tick));
            let day = day.ok_or(Invalid("finances"))?;
            let is_valid = earliest.is_some_and(|earliest| it.tick >= earliest)
                && it.tick <= tick
                && day < next_after(it.tick)
                && is_question(it.question)
                && !list[..at]
                    .iter()
                    .any(|old| is_same(old.question, it.question))
                && it.result.is_some() == (day <= tick)
                && it.result.is_none_or(|vote| is_vote(&vote));
            if !is_valid {
                return Err(Invalid("finances"));
            }
            earliest = Some(day);
        }
        Ok(Self { list })
    }

    /// Nothing if there is none.
    pub(crate) fn saved(&self) -> Option<Vec<SavedReferendum>> {
        (!self.list.is_empty()).then(|| self.list.clone())
    }

    /// Oldest first.
    pub fn list(&self) -> &[Referendum] {
        &self.list
    }

    /// The one that residents have not voted on yet.
    pub fn coming(&self) -> Option<Referendum> {
        self.list.last().copied().filter(|it| it.result.is_none())
    }

    /// The one about the same thing since the last election.
    pub fn about(&self, question: Question) -> Option<Referendum> {
        let mut list = self.list.iter();
        list.find(|it| is_same(it.question, question)).copied()
    }

    /// The percentage points that voters allowed.
    pub(crate) fn points(&self) -> u32 {
        let allowed = self.allowed().map(|question| match question {
            Question::Bonds => 0,
            Question::Taxes { points } => points,
        });
        allowed.max().unwrap_or(0)
    }

    pub(crate) fn allow_bonds(&self) -> bool {
        self.allowed().any(|question| question == Question::Bonds)
    }

    /// What voters said yes to.
    fn allowed(&self) -> impl Iterator<Item = Question> {
        let passed = self.list.iter();
        let passed = passed.filter(|it| it.result.as_ref().is_some_and(has_passed));
        passed.map(|it| it.question)
    }

    pub(crate) fn call(&mut self, tick: u64, question: Question) {
        self.list.push(Referendum {
            tick,
            question,
            campaign: false,
            result: None,
        });
    }

    /// The mayor speaks for a yes to what residents vote on next.
    pub(crate) fn speak(&mut self) {
        let coming = self.list.last_mut().filter(|it| it.result.is_none());
        if let Some(it) = coming {
            it.campaign = true;
        }
    }

    /// The share of voters whom the mayor lost, as they said no to what the mayor spoke for.
    pub fn rebuff(&self) -> f64 {
        let lost = self.list.iter().filter(|it| {
            let said_no = it.result.as_ref().is_some_and(|vote| !has_passed(vote));
            it.campaign && said_no
        });
        lost.count() as f64 * REBUFF
    }

    /// Counts the votes. A place that has become too small does not vote.
    pub(crate) fn hold(&mut self, opinion: Option<&Opinion>) {
        let whole = |votes: f64| round(votes) as u64;
        let voters = opinion.filter(|it| it.adults >= FEWEST_ADULTS);
        let vote = voters.map(|it| Vote {
            eligible: whole(it.adults),
            yes: whole(it.votes_for),
            no: whole(it.votes_against),
        });
        if vote.is_none() {
            self.list.pop();
        } else if let Some(last) = self.list.last_mut() {
            last.result = vote;
        }
    }

    pub(crate) fn forget(&mut self) {
        self.list.clear();
    }
}

/// Whether the mayor can ever ask this.
pub(crate) fn is_question(question: Question) -> bool {
    match question {
        Question::Bonds => true,
        Question::Taxes { points } => POINTS.contains(&points),
    }
}

fn is_vote(vote: &Vote) -> bool {
    let votes = vote.yes.checked_add(vote.no);
    vote.eligible >= FEWEST_ADULTS as u64 && votes.is_some_and(|votes| votes <= vote.eligible)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bonds::BondRefusal;
    use crate::city::City;
    use crate::elections::{TICKS_PER_TERM, is_won};
    use crate::taxes::TaxRefusal;

    const MORE: Question = Question::Taxes { points: 5 };

    fn rates(rate: f64) -> ByZone {
        ByZone {
            residential: rate,
            commercial: rate,
            industrial: rate,
        }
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

    fn changed(city: &City, change: impl FnOnce(&mut serde_json::Value)) -> City {
        let mut save = serde_json::from_str(&text(city)).unwrap();
        change(&mut save);
        load(&save.to_string()).ok().unwrap()
    }

    /// The council allows taxes of 10% at most.
    fn defeated() -> City {
        let mut city = City::living().ok().unwrap();
        run(&mut city, TICKS_PER_TERM);
        let city = changed(&city, |save| {
            let election = &mut save["elections"][0];
            election["votesFor"] = 0.into();
            election["taxLimit"] = serde_json::to_value(rates(0.1)).unwrap();
            // Nobody leads the council who could be content before the next election.
            save.as_object_mut().unwrap().remove("councilLeader");
            save.as_object_mut().unwrap().remove("opponent");
        });
        assert!(!is_won(&city.elections().results()[0]));
        city
    }

    /// Goes on until the vote, as if it had ended like this.
    fn decide(city: &mut City, question: Question, yes: u64, no: u64) {
        city.call_referendum(question).unwrap();
        run(city, day_of(city.tick));
        *city = changed(city, |save| {
            let list = save["referendums"].as_array_mut().unwrap();
            let result = &mut list.last_mut().unwrap()["result"];
            (result["yes"], result["no"]) = (yes.into(), no.into());
            result["eligible"] = (yes + no).into();
        });
    }

    #[test]
    fn a_yes_to_taxes_raises_the_limit_until_the_next_election() {
        let mut city = defeated();
        assert_eq!(city.set_taxes(rates(0.12)), Err(TaxRefusal::Council));
        decide(&mut city, MORE, 101, 100);
        assert_eq!(city.set_taxes(rates(0.15)), Ok(()));
        assert_eq!(city.set_taxes(rates(0.151)), Err(TaxRefusal::Council));
        assert_eq!(city.issue_bond(10_000.0, 24), Err(BondRefusal::Council));
        run(&mut city, 2 * TICKS_PER_TERM);
        assert_eq!(city.elections().referendums().list(), []);
    }

    #[test]
    fn a_yes_to_bonds_allows_only_bonds() {
        let mut city = defeated();
        decide(&mut city, Question::Bonds, 101, 100);
        assert_ne!(city.issue_bond(10_000.0, 24), Err(BondRefusal::Council));
        assert_eq!(city.set_taxes(rates(0.12)), Err(TaxRefusal::Council));
    }

    #[test]
    fn a_no_or_a_tie_allows_nothing_and_cannot_be_asked_again() {
        let mut city = defeated();
        decide(&mut city, MORE, 100, 100);
        decide(&mut city, Question::Bonds, 99, 100);
        assert_eq!(city.set_taxes(rates(0.12)), Err(TaxRefusal::Council));
        assert_eq!(city.issue_bond(10_000.0, 24), Err(BondRefusal::Council));
        for question in [Question::Bonds, MORE, Question::Taxes { points: 2 }] {
            let refusal = city.call_referendum(question);
            assert_eq!(refusal, Err(ReferendumRefusal::Answered));
        }
    }

    #[test]
    fn a_raised_limit_is_what_players_read_and_never_too_high() {
        assert_eq!(raised(&rates(0.09), 5), rates(0.14));
        assert_eq!(raised(&rates(0.07), 2), rates(0.09));
        assert_eq!(raised(&rates(0.2), 10), rates(HIGHEST_RATE));
    }

    #[test]
    fn residents_vote_on_the_day_and_the_city_pays_at_once() {
        let mut city = defeated();
        let expected = city.opinion_on(MORE).city.unwrap();
        let cash = city.treasury.balance();
        let price = price(expected.adults);
        assert!(price >= 25.0 * expected.adults && price < 25.0 * expected.adults + 100.0);
        assert_eq!(city.call_referendum(MORE), Ok(price));
        assert_eq!(city.treasury.balance(), cash - price);
        let paid = city.treasury.postings().last().unwrap();
        assert_eq!((paid.reason.as_str(), paid.amount), (REFERENDUM, -price));

        let day = TICKS_PER_TERM + NOTICE_TICKS;
        run(&mut city, day - 1);
        assert!(city.elections().referendums().coming().is_some());
        run(&mut city, day);
        assert_eq!(city.elections().referendums().coming(), None);
        let vote = city.elections().referendums().list()[0].result.unwrap();
        let opinion = city.opinion_on(MORE).city.unwrap();
        // Someone may be born, die or move after the vote in the same tick.
        let counts = [
            (vote.eligible, opinion.adults),
            (vote.yes, opinion.votes_for),
        ];
        for (count, expected) in counts.into_iter().chain([(vote.no, opinion.votes_against)]) {
            assert!(
                (count as f64 - expected).abs() <= 5.0,
                "{vote:?} {expected}"
            );
        }
    }

    #[test]
    fn votes_are_at_the_end_of_a_month() {
        assert_eq!(day_of(1_200), 1_350);
        assert_eq!(day_of(1_201), 1_400);
        let mut city = defeated();
        run(&mut city, TICKS_PER_TERM + 7);
        city.call_referendum(Question::Bonds).unwrap();
        run(&mut city, 1_399);
        assert!(city.elections().referendums().coming().is_some());
        run(&mut city, 1_400);
        assert_eq!(city.elections().referendums().coming(), None);
    }

    #[test]
    fn the_more_the_mayor_asks_for_the_fewer_say_yes() {
        let city = defeated();
        let share = |question| {
            let it = city.opinion_on(question).city.unwrap();
            it.votes_for / (it.votes_for + it.votes_against)
        };
        let of = |points| share(Question::Taxes { points });
        assert!(
            of(2) > of(5) && of(5) > of(10),
            "{} {} {}",
            of(2),
            of(5),
            of(10)
        );
        assert!(share(Question::Bonds) > of(10));
    }

    #[test]
    fn a_vote_that_cannot_be_changes_nothing() {
        let refused = |city: &mut City, question, why| {
            let before = text(city);
            assert_eq!(city.call_referendum(question), Err(why));
            assert_eq!(text(city), before);
        };
        let mut fine = City::living().ok().unwrap();
        refused(&mut fine, MORE, ReferendumRefusal::NotNeeded);

        let mut city = defeated();
        for points in [0, 3, u32::MAX] {
            let question = Question::Taxes { points };
            refused(&mut city, question, ReferendumRefusal::Points);
        }
        let cash = city.treasury.balance();
        let rest = cash - 1.0;
        city.treasury.try_debit(rest, "Test".to_owned()).unwrap();
        refused(&mut city, MORE, ReferendumRefusal::InsufficientFunds);
        city.treasury.credit(rest, "Test".to_owned());
        city.call_referendum(MORE).unwrap();
        refused(&mut city, Question::Bonds, ReferendumRefusal::Underway);

        let mut city = defeated();
        city.tick = 2 * TICKS_PER_TERM - NOTICE_TICKS;
        refused(&mut city, MORE, ReferendumRefusal::TooLate);
        city.tick -= 50;
        assert!(city.call_referendum(MORE).is_ok());
    }

    #[test]
    fn nobody_asks_for_taxes_that_can_be_no_higher() {
        let mut city = City::living().ok().unwrap();
        run(&mut city, TICKS_PER_TERM - 10);
        city.set_taxes(rates(HIGHEST_RATE)).unwrap();
        run(&mut city, TICKS_PER_TERM);
        assert!(!is_won(&city.elections().results()[0]));
        let refusal = city.call_referendum(MORE);
        assert_eq!(refusal, Err(ReferendumRefusal::Points));
        assert!(city.call_referendum(Question::Bonds).is_ok());
    }

    #[test]
    fn a_place_that_has_become_too_small_does_not_vote() {
        let mut votes = Referendums::default();
        votes.call(1_200, MORE);
        votes.hold(None);
        assert_eq!(votes, Referendums::default());
    }

    #[test]
    fn a_save_keeps_referendums() {
        let mut city = defeated();
        assert!(!text(&city).contains("\"referendums\""));
        city.call_referendum(MORE).unwrap();
        let mut loaded = load(&text(&city)).ok().unwrap();
        assert_eq!(text(&loaded), text(&city));
        run(&mut city, TICKS_PER_TERM + 200);
        run(&mut loaded, TICKS_PER_TERM + 200);
        assert!(city.elections().referendums().list()[0].result.is_some());
        assert_eq!(loaded.elections(), city.elections());
        assert_eq!(text(&load(&text(&city)).ok().unwrap()), text(&city));
        // Higher taxes that voters allowed.
        let mut city = defeated();
        decide(&mut city, MORE, 101, 100);
        city.set_taxes(rates(0.15)).unwrap();
        assert_eq!(text(&load(&text(&city)).ok().unwrap()), text(&city));
    }

    #[test]
    fn impossible_referendums_are_refused() {
        let vote = |yes, no| Vote {
            eligible: 200,
            yes,
            no,
        };
        let asked = |tick, question, result| Referendum {
            campaign: false,
            tick,
            question,
            result,
        };
        let is_valid =
            |list: &[Referendum], tick| Referendums::load(list.to_vec(), Some(1_200), tick).is_ok();
        let first = asked(1_200, MORE, Some(vote(100, 90)));
        let second = asked(1_350, Question::Bonds, Some(vote(0, 0)));
        assert!(is_valid(&[first, second], 1_500));
        assert!(is_valid(&[asked(1_200, MORE, None)], 1_349));
        assert!(is_valid(&[], 1_200));
        assert!(Referendums::load(vec![first], None, 1_500).is_err());
        assert!(Referendums::load(Vec::new(), None, 1_500).is_ok());
        let points = Question::Taxes { points: 3 };
        let few = Vote {
            eligible: 99,
            yes: 1,
            no: 1,
        };
        for (list, tick) in [
            (vec![asked(1_199, MORE, first.result)], 1_500),
            (vec![asked(1_400, MORE, None)], 1_399),
            (vec![asked(2_250, MORE, None)], 2_260),
            (vec![asked(u64::MAX, MORE, None)], u64::MAX),
            (vec![asked(1_200, points, first.result)], 1_500),
            (vec![asked(1_200, MORE, None)], 1_350),
            (vec![first], 1_349),
            (vec![asked(1_200, MORE, Some(vote(101, 100)))], 1_500),
            (vec![asked(1_200, MORE, Some(vote(u64::MAX, 1)))], 1_500),
            (vec![asked(1_200, MORE, Some(few))], 1_500),
            (
                vec![first, asked(1_349, Question::Bonds, second.result)],
                1_500,
            ),
            (vec![first, asked(1_350, MORE, second.result)], 1_500),
        ] {
            assert!(!is_valid(&list, tick), "{list:?} at {tick}");
        }
    }
}
