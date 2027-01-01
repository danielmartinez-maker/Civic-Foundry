//! What firms ask of the mayor, and what they remember of the answer.

use crate::Invalid;
use prism_domain::appeals::SavedAppeals;
pub use prism_domain::appeals::{
    SavedAnswer as Answer, SavedAppeal as Appeal, SavedFreight as Freight, Wish,
};
use prism_domain::petitions::Ending;
use prism_world::js_math::clamp;

use crate::petitions::NothingToAnswer;

/// Between two times when firms can ask for something: five months.
pub const TICKS_PER_APPEAL: u64 = 250;
/// How long the mayor has to answer.
const ANSWER_TICKS: u64 = 100;
/// One written continuance buys a month of administrative time, not a new promise.
pub const CONTINUANCE_TICKS: u64 = 50;
pub const CONTINUANCE_FEE: f64 = 250.0;
pub const CONTINUANCE_POSTING: &str = "Firm appeal continuance";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContinuanceRefusal {
    NoUnanswered,
    Expired,
    AlreadyContinued,
    InvalidDeadline,
    InsufficientFunds,
}

/// A real appeal is filed on the five-month cycle. Derive its filing tick from
/// the open response deadline, accounting for the single statutory extension.
fn filed(until: u64, continued: bool, tick: u64) -> bool {
    let term = ANSWER_TICKS + if continued { CONTINUANCE_TICKS } else { 0 };
    until <= prism_domain::js_math::MAX_SAFE_INTEGER as u64
        && until
            .checked_sub(term)
            .is_some_and(|at| at > 0 && at <= tick && at.is_multiple_of(TICKS_PER_APPEAL))
}
/// How long the mayor has to do what was promised.
pub const PROMISE_TICKS: u64 = 300;
const TICKS_PER_MONTH: u64 = 50;
/// How long firms and residents remember an answer.
pub const MEMORY: u64 = 600;
/// Fewer firms do not get together.
pub const FEWEST_FIRMS: u32 = 4;
/// More cannot be in any city.
const MOST_FIRMS: u32 = 1_000_000;
/// The share of voters whom the mayor loses for lower taxes of firms, if residents miss
/// everything.
const MOST_ENVY: f64 = 0.05;
/// Firms ask at most once for each wish while they remember.
const MOST_REMEMBERED: usize = WISHES.len();
/// Firms judge the deliveries of four months.
const FREIGHT_MONTHS: usize = 4;
/// Fewer deliveries say as much as this many, of which the others were in time.
const FEWEST_DELIVERIES: u64 = 5;

pub const WISHES: [Wish; 4] = [
    Wish::ProfitTax,
    Wish::PropertyTax,
    Wish::Utilities,
    Wish::Freight,
];

/// From where on firms complain, how much more bothers them as much as anything, and which
/// share of the way to that point they accept.
struct Limits {
    fine: f64,
    span: f64,
    accepted: f64,
}

fn limits(wish: Wish) -> Limits {
    let (fine, span, accepted) = match wish {
        Wish::ProfitTax => (0.05, 0.2, 0.5),
        Wish::PropertyTax => (0.12, 0.1, 0.5),
        Wish::Utilities => (0.05, 0.4, 0.0),
        // Five ticks late.
        Wish::Freight => (0.1, 0.6, 0.5),
    };
    Limits {
        fine,
        span,
        accepted,
    }
}

/// How bad each of `WISHES` is now: the shares of profits and of the tax base that firms
/// pay, the share of power or water that is missing, and how late deliveries come as a share of
/// a month.
pub type Burdens = [f64; 4];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Appeals(SavedAppeals);

/// How much firms trust the mayor more or less right after an answer.
fn weight(ending: Ending) -> f64 {
    match ending {
        Ending::Kept => 0.6,
        Ending::Declined => -0.1,
        Ending::Ignored => -0.3,
        Ending::Broken => -1.0,
    }
}

fn is_tax(wish: Wish) -> bool {
    match wish {
        Wish::ProfitTax | Wish::PropertyTax => true,
        Wish::Utilities | Wish::Freight => false,
    }
}

/// How late the deliveries between two counts came on average, as a share of a month.
fn lateness(from: Freight, to: Freight) -> f64 {
    let deliveries = to.deliveries.saturating_sub(from.deliveries);
    let each = (to.delay - from.delay) / deliveries.max(FEWEST_DELIVERIES) as f64;
    clamp(each / TICKS_PER_MONTH as f64, 0.0, 1.0)
}

fn of(burdens: &Burdens, wish: Wish) -> f64 {
    let at = WISHES.iter().position(|&it| it == wish);
    at.map_or(0.0, |at| burdens[at])
}

impl Appeals {
    pub(crate) fn load(
        saved: Option<SavedAppeals>,
        tick: u64,
        freight: Freight,
    ) -> Result<Self, Invalid> {
        let saved = saved.unwrap_or_default();
        let is_possible = |it: &Appeal| {
            let longest = if it.is_promised {
                (tick + PROMISE_TICKS).next_multiple_of(TICKS_PER_MONTH)
            } else {
                tick + ANSWER_TICKS + if it.continued { CONTINUANCE_TICKS } else { 0 }
            };
            (FEWEST_FIRMS..=MOST_FIRMS).contains(&it.firms)
                && (0.0..=1.0).contains(&it.target)
                && it.until > tick
                && it.until <= longest
                && it.until.is_multiple_of(TICKS_PER_MONTH)
                && (!it.continued || (!it.is_promised && filed(it.until, true, tick)))
        };
        let was_possible = |it: &Answer| {
            let can_envy = it.ending == Ending::Kept && is_tax(it.wish);
            let envy = if can_envy { 1.0 } else { 0.0 };
            it.tick <= tick && (0.0..=envy).contains(&it.envy)
        };
        let is_valid = saved.open.as_ref().is_none_or(is_possible)
            && saved.remembered.len() <= MOST_REMEMBERED
            && saved.remembered.iter().all(was_possible)
            && saved.remembered.is_sorted_by_key(|it| it.tick)
            && saved.freight.len() <= FREIGHT_MONTHS
            && saved.freight.iter().all(|it| it.delay >= 0.0)
            && saved
                .freight
                .iter()
                .chain([&freight])
                .is_sorted_by(|a, b| a.delay <= b.delay && a.deliveries <= b.deliveries);
        is_valid.then_some(Self(saved)).ok_or(Invalid("appeals"))
    }

    pub(crate) fn saved(&self) -> Option<SavedAppeals> {
        (*self != Self::default()).then(|| self.0.clone())
    }

    /// The one that waits for an answer or for what was promised.
    pub fn open(&self) -> Option<Appeal> {
        self.0.open
    }

    /// The answers of the last year, the oldest first.
    pub fn remembered(&self) -> &[Answer] {
        &self.0.remembered
    }

    /// The sum over all answers, each of which counts less the older it is.
    fn sum(&self, tick: u64, value: impl Fn(&Answer) -> f64) -> f64 {
        let answers = self.0.remembered.iter();
        answers.fold(0.0, |sum, it| {
            let left = MEMORY.saturating_sub(tick.saturating_sub(it.tick));
            sum + value(it) * left as f64 / MEMORY as f64
        })
    }

    /// How much firms trust the mayor, from -1 to 1.
    pub fn trust(&self, tick: u64) -> f64 {
        clamp(self.sum(tick, |it| weight(it.ending)), -1.0, 1.0)
    }

    /// The share of voters who are against the mayor because firms got lower taxes.
    pub fn envy(&self, tick: u64) -> f64 {
        self.sum(tick, |it| it.envy * MOST_ENVY)
    }

    /// How late deliveries came in the last months, as a share of a month, if there were these
    /// until now.
    pub(crate) fn late_freight(&self, now: Freight) -> f64 {
        let first = self.0.freight.first();
        first.map_or(0.0, |&first| lateness(first, now))
    }

    /// Notes at the end of a month how many deliveries there were.
    pub(crate) fn count_freight(&mut self, now: Freight) {
        if now.deliveries == 0 {
            return;
        }
        let months = &mut self.0.freight;
        months.push(now);
        let old = months.len().saturating_sub(FREIGHT_MONTHS);
        months.drain(..old);
    }

    /// The open appeal, if the mayor did not answer it yet.
    fn unanswered(&self) -> Result<Appeal, NothingToAnswer> {
        self.0
            .open
            .filter(|it| !it.is_promised)
            .ok_or(NothingToAnswer)
    }

    /// Preview the only valid response continuance. Nothing changes until the
    /// City has paid the charge from the Treasury.
    pub(crate) fn continuance_quote(&self, tick: u64) -> Result<Appeal, ContinuanceRefusal> {
        let appeal = self
            .unanswered()
            .map_err(|_| ContinuanceRefusal::NoUnanswered)?;
        if tick >= appeal.until {
            return Err(ContinuanceRefusal::Expired);
        }
        if appeal.continued {
            return Err(ContinuanceRefusal::AlreadyContinued);
        }
        if !filed(appeal.until, false, tick) {
            return Err(ContinuanceRefusal::InvalidDeadline);
        }
        let until = appeal
            .until
            .checked_add(CONTINUANCE_TICKS)
            .filter(|&until| until <= prism_domain::js_math::MAX_SAFE_INTEGER as u64)
            .ok_or(ContinuanceRefusal::InvalidDeadline)?;
        Ok(Appeal {
            until,
            continued: true,
            ..appeal
        })
    }

    pub(crate) fn record_continuance(&mut self, paid: Appeal) {
        self.0.open = Some(paid);
    }

    pub(crate) fn promise(&mut self, tick: u64) -> Result<Appeal, NothingToAnswer> {
        let promised = Appeal {
            until: (tick + PROMISE_TICKS).next_multiple_of(TICKS_PER_MONTH),
            is_promised: true,
            continued: false,
            ..self.unanswered()?
        };
        self.0.open = Some(promised);
        Ok(promised)
    }

    pub(crate) fn decline(&mut self, tick: u64) -> Result<Appeal, NothingToAnswer> {
        let declined = self.unanswered()?;
        self.end(Ending::Declined, tick, 0.0);
        Ok(declined)
    }

    fn end(&mut self, ending: Ending, tick: u64, missing: f64) {
        if let Some(Appeal { wish, .. }) = self.0.open.take() {
            let has_envy = ending == Ending::Kept && is_tax(wish);
            self.0.remembered.push(Answer {
                wish,
                tick,
                ending,
                envy: if has_envy {
                    clamp(missing, 0.0, 1.0)
                } else {
                    0.0
                },
            });
        }
    }

    /// The end of a month. `missing` is how much residents miss, from 0 to 1.
    pub(crate) fn review(
        &mut self,
        tick: u64,
        burdens: &Burdens,
        firms: u32,
        missing: impl FnOnce() -> f64,
    ) {
        self.0.remembered.retain(|it| it.tick + MEMORY > tick);
        let Some(open) = self.0.open else {
            if tick.is_multiple_of(TICKS_PER_APPEAL) {
                self.0.open = self.next(tick, burdens, firms);
            }
            return;
        };
        // Taxes are sums of small steps, which are not exact.
        if open.is_promised && of(burdens, open.wish) <= open.target + 1e-9 {
            self.end(Ending::Kept, tick, missing());
        } else if tick >= open.until {
            let ending = if open.is_promised {
                Ending::Broken
            } else {
                Ending::Ignored
            };
            self.end(ending, tick, 0.0);
        }
    }

    /// What bothers firms most, if it is bad enough.
    fn next(&self, tick: u64, burdens: &Burdens, firms: u32) -> Option<Appeal> {
        if firms < FEWEST_FIRMS {
            return None;
        }
        let is_settled = |wish| self.0.remembered.iter().any(|it| it.wish == wish);
        let wishes = WISHES.into_iter().filter(|&it| !is_settled(it));
        let badness = wishes.map(|it| (it, (of(burdens, it) - limits(it).fine) / limits(it).span));
        let worst = badness.reduce(|worst, it| if it.1 > worst.1 { it } else { worst });
        let (wish, _) = worst.filter(|it| it.1 > 1e-9)?;
        let Limits { fine, accepted, .. } = limits(wish);
        Some(Appeal {
            wish,
            firms: firms.min(MOST_FIRMS),
            target: fine + (of(burdens, wish) - fine) * accepted,
            until: tick + ANSWER_TICKS,
            is_promised: false,
            continued: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIGH_TAX: Burdens = [0.25, 0.0, 0.0, 0.0];

    fn freight(delay: f64, deliveries: u64) -> Freight {
        Freight { delay, deliveries }
    }

    fn review(appeals: &mut Appeals, tick: u64, burdens: Burdens) {
        appeals.review(tick, &burdens, 10, || 0.5);
    }

    fn asked(burdens: Burdens) -> Appeals {
        let mut appeals = Appeals::default();
        review(&mut appeals, 250, burdens);
        appeals
    }

    #[test]
    fn continuance_is_one_month_and_never_after_the_response_deadline() {
        let mut appeals = asked(HIGH_TAX);
        let before = appeals.clone();
        assert_eq!(
            appeals.continuance_quote(350),
            Err(ContinuanceRefusal::Expired)
        );
        assert_eq!(appeals, before);
        let continued = appeals.continuance_quote(349).unwrap();
        assert_eq!(continued.until, 400);
        assert!(continued.continued);
        appeals.record_continuance(continued);
        assert_eq!(
            appeals.continuance_quote(349),
            Err(ContinuanceRefusal::AlreadyContinued)
        );
        let saved = appeals.saved();
        assert_eq!(
            Appeals::load(saved, 349, Freight::default()),
            Ok(appeals.clone())
        );
        let promised = appeals.promise(349).unwrap();
        assert!(!promised.continued);
        assert_eq!(promised.until, 650);
        assert_eq!(
            appeals.continuance_quote(350),
            Err(ContinuanceRefusal::NoUnanswered)
        );
    }

    #[test]
    fn firms_ask_for_what_bothers_them_most() {
        let wish = |burdens| asked(burdens).open().map(|it| it.wish);
        assert_eq!(wish([0.05, 0.12, 0.05, 0.0]), None);
        assert_eq!(wish(HIGH_TAX), Some(Wish::ProfitTax));
        assert_eq!(wish([0.1, 0.0, 0.25, 0.0]), Some(Wish::Utilities));
        assert_eq!(wish([0.1, 0.2, 0.25, 0.0]), Some(Wish::PropertyTax));
        let target = asked(HIGH_TAX).open().unwrap().target;
        assert!((target - 0.15).abs() < 1e-12);
        let mut appeals = Appeals::default();
        appeals.review(250, &HIGH_TAX, FEWEST_FIRMS - 1, || 0.0);
        appeals.review(300, &HIGH_TAX, 10, || 0.0);
        assert_eq!(appeals, Appeals::default(), "too few firms, or too early");
    }

    #[test]
    fn a_kept_promise_wins_trust_and_costs_votes() {
        let mut appeals = asked(HIGH_TAX);
        appeals.promise(260).unwrap();
        assert!(appeals.promise(260).is_err() && appeals.decline(260).is_err());
        review(&mut appeals, 300, HIGH_TAX);
        assert_eq!(appeals.open().unwrap().until, 600);
        review(&mut appeals, 350, [0.15, 0.0, 0.0, 0.0]);
        assert_eq!(appeals.open(), None);
        assert_eq!(appeals.trust(350), 0.6);
        assert_eq!(appeals.trust(650), 0.3);
        assert_eq!(appeals.envy(350), 0.5 * MOST_ENVY);
        // Nobody asks again while everyone remembers.
        review(&mut appeals, 500, HIGH_TAX);
        assert_eq!(appeals.open(), None);
        review(&mut appeals, 1000, HIGH_TAX);
        assert_eq!(appeals.trust(1000), 0.0);
        assert!(appeals.open().is_some());
    }

    #[test]
    fn a_broken_promise_is_worse_than_no_answer() {
        let end = |answer: fn(&mut Appeals)| {
            let mut appeals = asked(HIGH_TAX);
            answer(&mut appeals);
            for tick in (300..=600).step_by(50) {
                review(&mut appeals, tick, HIGH_TAX);
            }
            assert_eq!(appeals.envy(600), 0.0);
            let Answer { tick, ending, .. } = appeals.remembered()[0];
            (ending, appeals.trust(tick))
        };
        assert_eq!(end(|_| ()), (Ending::Ignored, -0.3));
        let decline = |it: &mut Appeals| {
            it.decline(260).unwrap();
        };
        assert_eq!(end(decline), (Ending::Declined, -0.1));
        let promise = |it: &mut Appeals| {
            it.promise(260).unwrap();
        };
        assert_eq!(end(promise), (Ending::Broken, -1.0));
    }

    #[test]
    fn power_for_firms_is_good_for_everyone() {
        let mut appeals = asked([0.0, 0.0, 0.5, 0.0]);
        appeals.promise(250).unwrap();
        review(&mut appeals, 300, [0.0, 0.0, 0.05, 0.0]);
        assert_eq!((appeals.trust(300), appeals.envy(300)), (0.6, 0.0));
    }

    #[test]
    fn late_deliveries_count_for_four_months() {
        let mut appeals = Appeals::default();
        appeals.count_freight(Freight::default());
        assert_eq!(appeals, Appeals::default());
        // What was before is not known.
        assert_eq!(appeals.late_freight(freight(900.0, 30)), 0.0);
        appeals.count_freight(freight(900.0, 30));
        assert_eq!(appeals.late_freight(freight(1_100.0, 40)), 0.4);
        // One late truck is no reason to complain.
        assert_eq!(appeals.late_freight(freight(910.0, 31)), 0.04);
        for _ in 0..4 {
            appeals.count_freight(freight(1_100.0, 40));
        }
        assert_eq!(appeals.late_freight(freight(1_100.0, 50)), 0.0);
        let mut appeals = asked([0.0, 0.0, 0.0, 0.4]);
        let open = appeals.open().unwrap();
        assert_eq!((open.wish, open.target), (Wish::Freight, 0.25));
        appeals.promise(250).unwrap();
        review(&mut appeals, 300, [0.0, 0.0, 0.0, 0.25]);
        assert_eq!((appeals.trust(300), appeals.envy(300)), (0.6, 0.0));
    }

    #[test]
    fn only_possible_appeals_load() {
        let open = asked(HIGH_TAX).saved().unwrap();
        let load = |change: fn(&mut SavedAppeals)| {
            let mut saved = open.clone();
            saved.remembered.push(Answer {
                wish: Wish::Utilities,
                tick: 200,
                ending: Ending::Kept,
                envy: 0.0,
            });
            change(&mut saved);
            Appeals::load(Some(saved), 250, freight(30.0, 9)).is_ok()
        };
        assert!(load(|_| ()));
        let mistakes: [fn(&mut SavedAppeals); 13] = [
            |it| it.open.as_mut().unwrap().firms = 0,
            |it| it.open.as_mut().unwrap().target = f64::NAN,
            |it| it.open.as_mut().unwrap().until = 250,
            |it| it.open.as_mut().unwrap().until = 400,
            |it| it.remembered[0].tick = 251,
            |it| it.remembered[0].envy = 0.5,
            |it| it.remembered = vec![it.remembered[0]; 5],
            |it| it.freight = vec![freight(0.0, 1); 5],
            |it| it.freight = vec![freight(-1.0, 1)],
            |it| it.freight = vec![freight(f64::NAN, 1)],
            |it| it.freight = vec![freight(31.0, 9)],
            |it| it.freight = vec![freight(1.0, 10)],
            |it| it.freight = vec![freight(2.0, 2), freight(1.0, 2)],
        ];
        for (at, mistake) in mistakes.into_iter().enumerate() {
            assert!(!load(mistake), "{at}");
        }
    }
}
