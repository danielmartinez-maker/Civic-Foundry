//! Officials who take money from the city, those who find out, and what that does to the
//! trust in city hall.

use prism_domain::oversight::{SavedEnd, SavedFraud, SavedOversight, SavedScandal};
use prism_world::js_math::{clamp, clamp01};

pub use prism_domain::oversight::End;

pub type Fraud = SavedFraud;
pub type Scandal = SavedScandal;

/// The reason in the books for money that comes back.
pub const RETURNED: &str = "Money back after fraud";
/// What auditors cost each month, and the share of the running costs on top.
const AUDITORS: f64 = 100.0;
const PER_COST: f64 = 0.02;
/// The chance in a month that an official starts to take money, in a city that pays `LARGE`
/// or more each month.
const TEMPTATION: f64 = 0.04;
const LARGE: f64 = 5_000.0;
/// How much less likely that is with auditors.
const DETERRED: f64 = 0.5;
/// The share of the running costs that is gone then.
const TAKEN: f64 = 0.04;
/// The chance in a month that auditors find it.
const AUDIT: f64 = 0.25;
/// The same for newspapers, and if everyone can read the books.
const REPORTERS: f64 = 0.05;
const READERS: f64 = 0.1;
/// The share of the money that the city gets back if it looks for it itself.
pub const BACK: f64 = 0.5;
/// It is clear after this many ticks what happened.
pub const CLEAR: u64 = 150;
/// The chance that reporters find a proof.
pub const PROOF: f64 = 0.5;
/// The share of voters whom a scandal turns against the mayor.
pub const SCANDAL: f64 = 0.05;
/// Those who come back if the mayor admits it.
pub const HONEST: f64 = 0.03;
/// Those who believe the mayor who denies it.
pub const BELIEVED: f64 = 0.02;
/// Those who leave when there is a proof, and if the mayor denied it.
pub const PROVEN: f64 = 0.02;
pub const LIED: f64 = 0.07;
/// Never more than this.
const MOST: f64 = 0.15;
/// So many trust the mayor again each month, and twice as many with auditors.
const FORGIVEN: f64 = 0.002;

/// Fraud that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidOversight;

/// The mayor cannot say anything about it: there is no scandal, or the mayor denied it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NothingToSay;

/// How lucky everyone is in a month. All go from 0 to 1, and low numbers mean that it
/// happens.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Luck {
    pub official: f64,
    pub auditors: f64,
    pub reporters: f64,
    pub proof: f64,
}

/// What a month is like for those who take money, and those who look for it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Month {
    /// What it costs to run the city.
    pub cost: f64,
    /// What an official took of that.
    pub taken: f64,
    pub has_newspapers: bool,
    pub has_public_books: bool,
}

/// What auditors ask each month of a city with these running costs.
pub fn auditors_price(cost: f64) -> f64 {
    AUDITORS + PER_COST * cost
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Oversight(SavedOversight);

impl Oversight {
    pub(crate) fn load(saved: Option<SavedOversight>, now: u64) -> Result<Self, InvalidOversight> {
        let saved = saved.unwrap_or_default();
        let is_money = |it: f64| it.is_finite() && it >= 0.0;
        let is_valid = saved
            .fraud
            .is_none_or(|it| it.since <= now && is_money(it.taken))
            && saved
                .scandal
                .is_none_or(|it| it.since <= now && now - it.since < CLEAR && is_money(it.taken))
            && (saved.fraud.is_none() || saved.scandal.is_none())
            && saved
                .last
                .is_none_or(|it| it.tick <= now && is_money(it.returned))
            && (0.0..=MOST).contains(&saved.distrust);
        is_valid.then_some(Self(saved)).ok_or(InvalidOversight)
    }

    pub(crate) fn saved(&self) -> Option<SavedOversight> {
        (*self != Self::default()).then(|| self.0.clone())
    }

    pub fn has_auditors(&self) -> bool {
        self.0.auditors
    }

    pub(crate) fn pay_auditors(&mut self, is_paid: bool) {
        self.0.auditors = is_paid;
    }

    /// What newspapers wrote about, until it is clear what happened.
    pub fn scandal(&self) -> Option<Scandal> {
        self.0.scandal
    }

    /// How the last fraud ended that anybody found, when, and how much came back.
    pub fn last(&self) -> Option<SavedEnd> {
        self.0.last
    }

    /// The share of voters who are against the mayor because of scandals.
    pub fn distrust(&self) -> f64 {
        self.0.distrust
    }

    /// Of the running costs, how much an official adds this month. Players see it as costs
    /// that nobody can explain.
    pub(crate) fn unexplained(&self, cost: f64) -> f64 {
        if self.0.fraud.is_some() {
            cost * TAKEN
        } else {
            0.0
        }
    }

    fn turn(&mut self, voters: f64) {
        self.0.distrust = clamp(self.0.distrust + voters, 0.0, MOST);
    }

    fn end(&mut self, tick: u64, end: End, returned: f64) -> f64 {
        self.0.last = Some(SavedEnd {
            tick,
            end,
            returned,
        });
        returned
    }

    /// The mayor admits it. Returns the money that comes back.
    pub(crate) fn admit(&mut self, tick: u64) -> Result<f64, NothingToSay> {
        let open = self.0.scandal.filter(|it| !it.denied);
        let scandal = open.ok_or(NothingToSay)?;
        self.0.scandal = None;
        self.turn(-HONEST);
        Ok(self.end(tick, End::Admitted, scandal.taken * BACK))
    }

    /// The mayor says that nothing happened.
    pub(crate) fn deny(&mut self) -> Result<(), NothingToSay> {
        let open = self.0.scandal.as_mut().filter(|it| !it.denied);
        open.ok_or(NothingToSay)?.denied = true;
        self.turn(-BELIEVED);
        Ok(())
    }

    /// The month that ends now. Returns the money that comes back.
    pub(crate) fn pass_month(&mut self, tick: u64, month: Month, luck: Luck) -> f64 {
        let speed = if self.0.auditors { 2.0 } else { 1.0 };
        self.turn(-FORGIVEN * speed);
        if let Some(scandal) = self.0.scandal {
            if scandal.since + CLEAR > tick {
                return 0.0;
            }
            self.0.scandal = None;
            if luck.proof >= PROOF {
                return self.end(tick, End::Forgotten, 0.0);
            }
            self.turn(if scandal.denied { LIED } else { PROVEN });
            return self.end(tick, End::Proven, 0.0);
        }
        let Some(mut fraud) = self.0.fraud else {
            let deterred = if self.0.auditors { DETERRED } else { 1.0 };
            let chance = TEMPTATION * clamp01(month.cost / LARGE) * deterred;
            if month.has_newspapers && luck.official < chance {
                self.0.fraud = Some(Fraud {
                    since: tick,
                    taken: 0.0,
                });
            }
            return 0.0;
        };
        fraud.taken += month.taken;
        self.0.fraud = Some(fraud);
        if self.0.auditors && luck.auditors < AUDIT {
            self.0.fraud = None;
            return self.end(tick, End::Audited, fraud.taken * BACK);
        }
        let chance = if month.has_public_books {
            READERS
        } else {
            REPORTERS
        };
        if month.has_newspapers && luck.reporters < chance {
            self.0.fraud = None;
            self.0.scandal = Some(Scandal {
                since: tick,
                taken: fraud.taken,
                denied: false,
            });
            self.turn(SCANDAL);
        }
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONTH: Month = Month {
        cost: 5_000.0,
        taken: 200.0,
        has_newspapers: true,
        has_public_books: false,
    };
    /// Nothing happens.
    const QUIET: Luck = Luck {
        official: 1.0,
        auditors: 1.0,
        reporters: 1.0,
        proof: 1.0,
    };

    fn stolen() -> Oversight {
        let mut oversight = Oversight::default();
        let luck = Luck {
            official: 0.0,
            ..QUIET
        };
        assert_eq!(oversight.pass_month(50, MONTH, luck), 0.0);
        assert_eq!(oversight.unexplained(5_000.0), 200.0);
        oversight
    }

    fn scandal() -> Oversight {
        let mut oversight = stolen();
        let luck = Luck {
            reporters: 0.04,
            ..QUIET
        };
        oversight.pass_month(100, MONTH, luck);
        assert_eq!(oversight.distrust(), SCANDAL);
        assert_eq!(oversight.unexplained(5_000.0), 0.0, "the official is gone");
        oversight
    }

    #[test]
    fn auditors_find_fraud_in_silence_and_bring_half_of_the_money_back() {
        let mut oversight = stolen();
        oversight.pass_month(100, MONTH, QUIET);
        oversight.pay_auditors(true);
        let luck = Luck {
            auditors: 0.0,
            ..QUIET
        };
        assert_eq!(oversight.pass_month(150, MONTH, luck), 200.0);
        assert_eq!((oversight.distrust(), oversight.scandal()), (0.0, None));
        assert_eq!(oversight.last().map(|it| it.end), Some(End::Audited));
    }

    #[test]
    fn a_mayor_who_admits_it_loses_little() {
        let mut oversight = scandal();
        assert_eq!(oversight.admit(110), Ok(100.0));
        assert!((oversight.distrust() - 0.02).abs() < 1e-12);
        assert_eq!(oversight.admit(110), Err(NothingToSay));
        assert_eq!(oversight.deny(), Err(NothingToSay));
    }

    #[test]
    fn to_deny_it_goes_well_or_becomes_worse() {
        let after = |is_denied: bool, proof: f64| {
            let mut oversight = scandal();
            if is_denied {
                assert_eq!(oversight.deny(), Ok(()));
                assert_eq!(oversight.deny(), Err(NothingToSay));
                assert_eq!(oversight.admit(120), Err(NothingToSay));
            }
            for tick in [150, 200, 250] {
                assert!(oversight.scandal().is_some());
                oversight.pass_month(tick, MONTH, Luck { proof, ..QUIET });
            }
            assert_eq!(oversight.scandal(), None);
            oversight.distrust()
        };
        let [lucky, silent, caught_silent, caught] =
            [(true, 1.0), (false, 1.0), (false, 0.0), (true, 0.0)].map(|it| after(it.0, it.1));
        assert!(lucky < silent && silent < caught_silent && caught_silent < caught);
    }

    #[test]
    fn trust_comes_back_sooner_with_auditors() {
        let months = |has_auditors: bool| {
            let mut oversight = scandal();
            oversight.admit(110).unwrap();
            oversight.pay_auditors(has_auditors);
            (1..)
                .find(|it| {
                    oversight.pass_month(100 + it * 50, MONTH, QUIET);
                    oversight.distrust() == 0.0
                })
                .unwrap()
        };
        assert!(months(true) < months(false));
    }

    #[test]
    fn fraud_that_cannot_be_is_refused() {
        let scandal = scandal().saved().unwrap();
        assert!(Oversight::load(Some(scandal.clone()), 100).is_ok());
        assert!(Oversight::load(Some(scandal.clone()), 99).is_err(), "later");
        assert!(Oversight::load(Some(scandal.clone()), 250).is_err(), "over");
        let both = SavedOversight {
            fraud: stolen().0.fraud,
            ..scandal.clone()
        };
        let many = SavedOversight {
            distrust: 0.5,
            ..scandal
        };
        for wrong in [both, many] {
            assert_eq!(Oversight::load(Some(wrong), 100), Err(InvalidOversight));
        }
        assert_eq!(Oversight::default().saved(), None);
    }
}
