//! Those who stand against the mayor. Before an election, somebody talks about what
//! residents find worst, and voters care more about it. After a defeat, that person leads
//! the council, which only watches the money until the topic is better.

use prism_domain::elections::SavedOpponent;

use crate::elections::{FEWEST_ADULTS, is_season, next_after};
use crate::opinion::{CONCERNS, Concern, Opinion};
use crate::weather::hash_unit;

/// Somebody who stands against the mayor, or leads the council.
pub type Opponent = SavedOpponent;

/// How much more people care about an opponent's topic when they vote.
pub(crate) const PULL: f64 = 1.5;
/// How much more satisfied residents have to be with it before an opponent has nothing left
/// to say.
const BETTER: f64 = 0.05;
/// The same, before the council stops to watch the money.
const MUCH_BETTER: f64 = 0.1;

/// Nobody listens to somebody who talks about less than this.
const SORE: f64 = 0.01;

const FIRST_NAMES: [&str; 16] = [
    "Robin", "Alex", "Kim", "Noa", "Sasha", "Quinn", "Jo", "Mika", "Charlie", "Andrea", "Toni",
    "Lou", "Sam", "Nikita", "Jules", "Rowan",
];
const LAST_NAMES: [&str; 16] = [
    "Falkenrath",
    "Oduya",
    "Brandwick",
    "Marchetta",
    "Ilvesson",
    "Tanabara",
    "Corriveau",
    "Hollowell",
    "Zelenko",
    "Abernay",
    "Quispeira",
    "Lindqvast",
    "Okonjima",
    "Vasquero",
    "Thistlewood",
    "Rahmanov",
];

/// Who stands in the election on a day. They are made up, and always the same on a map.
pub fn name(seed: u32, election: u64) -> String {
    let pick = |names: &[&'static str; 16], key| {
        let at = (hash_unit(seed, election, key) * 16.0) as usize;
        names[at.min(15)]
    };
    let first = pick(&FIRST_NAMES, "first name");
    format!("{first} {}", pick(&LAST_NAMES, "last name"))
}

/// A satisfaction that is higher by this, or halfway to all that is possible.
fn raised(satisfaction: f64, by: f64) -> f64 {
    f64::min(satisfaction + by, f64::midpoint(satisfaction, 1.0))
}

/// How satisfied residents have to be with the topic before nobody listens to an opponent.
pub fn answer(opponent: &Opponent) -> f64 {
    raised(opponent.satisfaction, BETTER)
}

/// The same, for a council to stop watching the money.
pub fn relief(leader: &Opponent) -> f64 {
    raised(leader.satisfaction, MUCH_BETTER)
}

/// What turns the most voters against the mayor if somebody talks about it: people care
/// about it, and it is worse than the rest.
fn sorest(opinion: &Opinion) -> Option<Concern> {
    let judgments = || opinion.judgments.iter();
    let usual = judgments().fold(0.0, |sum, it| sum + it.importance * it.satisfaction);
    let gaps = judgments().map(|it| it.importance * (usual - it.satisfaction));
    let worst = CONCERNS.into_iter().zip(gaps).filter(|it| it.1 > SORE);
    let worst = worst.reduce(|worst, it| if it.1 > worst.1 { it } else { worst });
    worst.map(|it| it.0)
}

/// Who stands against the mayor from now on. `None` too long before the election, in small
/// places, and if nothing is much worse than the rest.
pub(crate) fn stand(tick: u64, opinion: &Opinion) -> Option<Opponent> {
    if !is_season(tick) || opinion.adults < FEWEST_ADULTS {
        return None;
    }
    let topic = sorest(opinion)?;
    Some(Opponent {
        tick,
        topic,
        satisfaction: opinion.of(topic).satisfaction,
        is_answered: false,
    })
}

/// Whether a saved one can stand in the next election.
pub(crate) fn can_stand(it: &Opponent, now: u64) -> bool {
    it.tick <= now && is_season(it.tick) && next_after(it.tick) == next_after(now) && has_topic(it)
}

pub(crate) fn has_topic(it: &Opponent) -> bool {
    (0.0..=1.0).contains(&it.satisfaction)
}

/// What the mayor and the opponent talk about.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Topics {
    pub mayor: Option<Concern>,
    pub opponent: Option<Concern>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_made_up_and_do_not_change() {
        assert_eq!(name(1, 1_200), name(1, 1_200));
        let names: std::collections::BTreeSet<_> =
            (1..=20).map(|term| name(7, term * 1_200)).collect();
        assert!(names.len() > 14, "{names:?}");
    }

    #[test]
    fn nobody_has_to_reach_the_impossible() {
        let at = |satisfaction| Opponent {
            tick: 900,
            topic: Concern::Parks,
            satisfaction,
            is_answered: false,
        };
        assert_eq!(answer(&at(0.25)), 0.3);
        assert_eq!(relief(&at(0.5)), 0.6);
        assert!(relief(&at(0.98)) < 1.0);
    }
}
