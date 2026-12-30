//! Promises before elections. A promise wins votes in the next election. By the one after
//! that, residents must be more satisfied with what it was about, or it costs more votes
//! than it won.

pub use prism_domain::promises::SavedPromise as Promise;

use crate::elections::{TICKS_PER_TERM, is_season, next_after};

/// The share of voters whom a new promise wins.
pub const HOPE: f64 = 0.03;
/// The share whom a promise wins once it is kept.
pub const KEPT: f64 = 0.04;
/// The share whom it loses if it is not kept when the next campaigns begin.
pub const BROKEN: f64 = 0.08;
/// How much more satisfied residents must be.
pub const RISE: f64 = 0.1;

/// Why the mayor cannot promise something.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PromiseRefusal {
    TermLimited,
    /// The city is too small to vote.
    NoVote,
    TooEarly,
    /// Voters wait for what the mayor promised earlier.
    Underway,
    /// Nobody can judge the city by this yet.
    NotKnown,
    /// It can hardly become better.
    GoodAlready,
}

/// A saved promise that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidPromise;

/// Whether something can still become better by as much as a promise needs.
pub(crate) fn can_rise(satisfaction: f64) -> bool {
    (0.0..=1.0 - RISE).contains(&satisfaction)
}

/// How satisfied residents must be for it to be kept.
pub fn goal(promise: &Promise) -> f64 {
    promise.satisfaction + RISE
}

/// The election by which it must be kept.
pub fn due(promise: &Promise) -> u64 {
    next_after(promise.tick) + TICKS_PER_TERM
}

/// `now` is the tick of the city.
pub(crate) fn load(saved: Option<Promise>, now: u64) -> Result<Option<Promise>, InvalidPromise> {
    let is_valid = saved.is_none_or(|it| {
        it.tick <= now && is_season(it.tick) && now < due(&it) && can_rise(it.satisfaction)
    });
    is_valid.then_some(saved).ok_or(InvalidPromise)
}

/// The share of voters whom a promise wins at a tick, or loses if it is below 0.
pub fn swing(promise: &Promise, now: u64) -> f64 {
    if now <= next_after(promise.tick) {
        HOPE
    } else if promise.is_kept {
        KEPT
    } else if is_judged(promise, now) {
        -BROKEN
    } else {
        0.0
    }
}

/// Whether voters ask by now what became of it. They also do on election day.
pub fn is_judged(promise: &Promise, now: u64) -> bool {
    now >= due(promise) || (now > next_after(promise.tick) && is_season(now))
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_domain::elections::Concern;

    fn promise() -> Promise {
        Promise {
            tick: 1_000,
            topic: Concern::Health,
            satisfaction: 0.5,
            is_kept: false,
        }
    }

    #[test]
    fn it_wins_votes_first_and_must_be_kept_later() {
        let open = promise();
        assert_eq!((due(&open), goal(&open)), (2_400, 0.6));
        for tick in [1_000, 1_200] {
            assert_eq!(swing(&open, tick), HOPE);
        }
        for tick in [1_201, 2_099] {
            assert_eq!(swing(&open, tick), 0.0);
        }
        for tick in [2_100, 2_400] {
            assert_eq!(swing(&open, tick), -BROKEN);
        }
        let is_kept = true;
        let kept = Promise { is_kept, ..open };
        assert_eq!(swing(&kept, 1_100), HOPE);
        assert_eq!(swing(&kept, 1_300), KEPT);
        assert_eq!(swing(&kept, 2_400), KEPT);
    }

    #[test]
    fn saves_only_have_promises_that_can_be() {
        let load = |tick, satisfaction, now| {
            let saved = Promise {
                tick,
                satisfaction,
                ..promise()
            };
            load(Some(saved), now)
        };
        assert!(load(1_000, 0.5, 1_000).is_ok());
        assert!(load(1_000, 0.9, 2_399).is_ok());
        for (tick, satisfaction, now) in [
            (1_000, 0.5, 999),
            (800, 0.5, 1_000),
            (1_000, 0.5, 2_400),
            (1_000, 0.95, 1_000),
            (1_000, -0.1, 1_000),
            (1_000, f64::NAN, 1_000),
        ] {
            assert_eq!(load(tick, satisfaction, now), Err(InvalidPromise));
        }
        assert_eq!(super::load(None, 0), Ok(None));
    }
}
