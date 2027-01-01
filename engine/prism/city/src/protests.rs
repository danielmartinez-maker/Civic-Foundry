//! Protests: residents of a district who have been against the mayor for long, or to whom
//! the mayor broke a promise, march and close a street.

use crate::Invalid;
use std::collections::BTreeMap;

pub use prism_domain::protests::Outcome;
use prism_domain::protests::{SavedMarch, SavedMood, SavedOutcome, SavedProtests, SavedTalks};
use prism_world::js_math::round;

use crate::elections::TICKS_PER_TERM;
use crate::opinion::{CONCERNS, Concern, Opinion};

const TICKS_PER_MONTH: u64 = 50;
/// When people march.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Temper {
    /// They are angry if fewer than this share of them approve of the city.
    pub angry: f64,
    /// They march after so many angry months in a row.
    pub patience: u32,
}

/// People whom nobody asks before others build next to them.
pub const USUAL: Temper = Temper {
    angry: 0.35,
    patience: 3,
};
/// After a broken promise they do not wait, unless more than this share approve.
const FORGIVING: f64 = 0.5;
/// Fewer adults do not make a march.
const FEWEST_ADULTS: f64 = 50.0;
/// The share of those against the mayor who march.
const MARCHING: f64 = 0.2;
/// How long a march closes a street.
pub const MARCH_TICKS: u64 = 100;
/// How long it takes at least from one march to the next in a district.
pub const CALM_TICKS: u64 = 400;
/// How long the mayor has after talks.
pub const TALK_TICKS: u64 = 400;
/// How many more have to approve by then.
const BETTER: f64 = 0.05;
/// All marches of a term together change no more than this share of the votes.
const MOST_SWING: f64 = 0.15;
/// More cannot be in any city.
const MOST_PEOPLE: u64 = 1_000_000_000;
/// There is no time for more in a term.
const MOST_REMEMBERED: usize = 1_024;

/// Why the mayor cannot answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtestRefusal {
    NoMarch,
    /// There is no police station.
    NoPolice,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct March {
    /// The position of the district.
    pub district: usize,
    pub about: Concern,
    pub people: u64,
    /// The share of adults there who approved of the city when it began, from 0 to 1.
    pub approval: f64,
    /// The tick when they go home.
    pub until: u64,
}

/// What the mayor told people after a march.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Talks {
    /// The share of adults who have to approve of the city, from 0 to 1.
    pub target: f64,
    pub until: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub district: usize,
    pub tick: u64,
    pub outcome: Outcome,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Mood {
    /// Angry months in a row.
    months: u32,
    /// Nobody marches again before this tick.
    calm_until: u64,
}

/// The share of the voters of a district whom an outcome wins, or loses if it is below 0.
pub fn swing(outcome: Outcome) -> f64 {
    match outcome {
        Outcome::Kept => 0.04,
        Outcome::Waited => -0.03,
        Outcome::Cleared => -0.06,
        Outcome::Broken => -0.08,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Protests {
    /// By district. Those with nothing to remember are not there.
    moods: BTreeMap<usize, Mood>,
    march: Option<March>,
    /// By district.
    talks: BTreeMap<usize, Talks>,
    /// Oldest first.
    remembered: Vec<Memory>,
}

/// What residents miss most, whoever could change it.
fn worst(opinion: &Opinion) -> Concern {
    let losses = CONCERNS.into_iter().map(|about| {
        let judged = opinion.of(about);
        (about, judged.importance * (1.0 - judged.satisfaction))
    });
    let most = losses.reduce(|most, it| if it.1 > most.1 { it } else { most });
    most.map_or(Concern::Work, |it| it.0)
}

fn opponents(opinion: &Opinion) -> f64 {
    opinion.adults * (1.0 - opinion.approval)
}

impl Protests {
    /// `districts` is how many the city has.
    pub(crate) fn load(
        saved: Option<SavedProtests>,
        tick: u64,
        districts: usize,
    ) -> Result<Self, Invalid> {
        let SavedProtests {
            moods,
            march,
            talks,
            remembered,
        } = saved.unwrap_or_default();
        let position = |number: u32| {
            let position = (number as usize).checked_sub(1);
            position
                .filter(|&it| it < districts)
                .ok_or(Invalid("protests"))
        };
        let is_coming = |until: u64, most: u64| {
            until > tick && until <= tick + most && until.is_multiple_of(TICKS_PER_MONTH)
        };
        let mut known = Self::default();
        for it in moods {
            let mood = Mood {
                months: it.months,
                calm_until: it.calm_until,
            };
            let is_possible = mood != Mood::default()
                && u64::from(mood.months) <= tick / TICKS_PER_MONTH
                && mood.calm_until <= tick + CALM_TICKS;
            if !is_possible || known.moods.insert(position(it.district)?, mood).is_some() {
                return Err(Invalid("protests"));
            }
        }
        if let Some(it) = march {
            let is_possible = is_coming(it.until, MARCH_TICKS)
                && (1..=MOST_PEOPLE).contains(&it.people)
                && (0.0..=1.0).contains(&it.approval);
            if !is_possible {
                return Err(Invalid("protests"));
            }
            known.march = Some(March {
                district: position(it.district)?,
                about: it.about,
                people: it.people,
                approval: it.approval,
                until: it.until,
            });
        }
        for it in talks {
            let is_possible = (0.0..=1.0).contains(&it.target)
                && is_coming(it.until, TALK_TICKS + TICKS_PER_MONTH);
            let talks = Talks {
                target: it.target,
                until: it.until,
            };
            if !is_possible || known.talks.insert(position(it.district)?, talks).is_some() {
                return Err(Invalid("protests"));
            }
        }
        if remembered.len() > MOST_REMEMBERED {
            return Err(Invalid("protests"));
        }
        // Everything from before the last election is forgotten.
        let mut last = tick / TICKS_PER_TERM * TICKS_PER_TERM;
        for it in remembered {
            if it.tick < last || it.tick > tick {
                return Err(Invalid("protests"));
            }
            last = it.tick;
            known.remembered.push(Memory {
                district: position(it.district)?,
                tick: it.tick,
                outcome: it.outcome,
            });
        }
        Ok(known)
    }

    /// `None` if there is nothing to save.
    pub(crate) fn saved(&self) -> Option<SavedProtests> {
        let number = |district: usize| district as u32 + 1;
        let moods = self.moods.iter().map(|(&district, it)| SavedMood {
            district: number(district),
            months: it.months,
            calm_until: it.calm_until,
        });
        let talks = self.talks.iter().map(|(&district, it)| SavedTalks {
            district: number(district),
            target: it.target,
            until: it.until,
        });
        let remembered = self.remembered.iter().map(|it| SavedOutcome {
            district: number(it.district),
            tick: it.tick,
            outcome: it.outcome,
        });
        let saved = SavedProtests {
            moods: moods.collect(),
            march: self.march.map(|it| SavedMarch {
                district: number(it.district),
                about: it.about,
                people: it.people,
                approval: it.approval,
                until: it.until,
            }),
            talks: talks.collect(),
            remembered: remembered.collect(),
        };
        (*self != Self::default()).then_some(saved)
    }

    /// Those who are on a street now.
    pub fn march(&self) -> Option<March> {
        self.march
    }

    /// What people wait for after talks, by the position of their district.
    pub fn talks(&self) -> &BTreeMap<usize, Talks> {
        &self.talks
    }

    /// What people remember since the last election, oldest first.
    pub fn remembered(&self) -> &[Memory] {
        &self.remembered
    }

    /// The district that has been angry for longest, and for how many months.
    pub fn angriest(&self) -> Option<(usize, u32)> {
        let angry = self.moods.iter().filter(|it| it.1.months > 0);
        let angry = angry.map(|(&district, it)| (district, it.months));
        angry.reduce(|most, it| if it.1 > most.1 { it } else { most })
    }

    /// The share of the voters of a district whom marches won or lost.
    pub(crate) fn swing_in(&self, district: usize) -> f64 {
        let here = self.remembered.iter().filter(|it| it.district == district);
        let sum = here.fold(0.0, |sum, it| sum + swing(it.outcome));
        sum.clamp(-MOST_SWING, MOST_SWING)
    }

    /// The same city if what goes on now ended like this.
    pub(crate) fn after(&self, outcome: Outcome, tick: u64) -> Self {
        let mut after = self.clone();
        if let Some(march) = after.march.take() {
            after.remember(march.district, tick, outcome);
        }
        after
    }

    fn remember(&mut self, district: usize, tick: u64, outcome: Outcome) {
        self.remembered.push(Memory {
            district,
            tick,
            outcome,
        });
    }

    /// Everyone goes home, and expects that more people approve of the city soon.
    pub(crate) fn talk(&mut self, tick: u64) -> Result<March, ProtestRefusal> {
        let march = self.march.take().ok_or(ProtestRefusal::NoMarch)?;
        let talks = Talks {
            target: f64::min(1.0, march.approval + BETTER),
            until: (tick + TALK_TICKS).next_multiple_of(TICKS_PER_MONTH),
        };
        self.talks.insert(march.district, talks);
        Ok(march)
    }

    /// The police send everyone home.
    pub(crate) fn clear(&mut self, tick: u64) -> Result<March, ProtestRefusal> {
        let march = self.march.take().ok_or(ProtestRefusal::NoMarch)?;
        self.remember(march.district, tick, Outcome::Cleared);
        Ok(march)
    }

    /// After an election.
    pub(crate) fn forget(&mut self) {
        self.remembered.clear();
    }

    /// Each month, with what the districts where adults live think. `betrayed` is the
    /// district to which the mayor broke a promise in this month. Returns a new march.
    pub(crate) fn review(
        &mut self,
        tick: u64,
        districts: &[(usize, Opinion)],
        betrayed: Option<usize>,
        temper: Temper,
    ) -> Option<March> {
        let opinion_of = |district: usize| {
            let here = districts.iter().find(|it| it.0 == district);
            here.map(|it| it.1)
        };
        for (district, talks) in std::mem::take(&mut self.talks) {
            // Without anyone there, nobody remembers.
            let Some(opinion) = opinion_of(district) else {
                continue;
            };
            if opinion.approval >= talks.target {
                self.remember(district, tick, Outcome::Kept);
            } else if tick >= talks.until {
                self.remember(district, tick, Outcome::Broken);
            } else {
                self.talks.insert(district, talks);
            }
        }
        if let Some(march) = self.march.filter(|it| tick >= it.until) {
            self.march = None;
            if opinion_of(march.district).is_some() {
                self.remember(march.district, tick, Outcome::Waited);
            }
        }

        let is_angry = |it: &Opinion| it.adults >= FEWEST_ADULTS && it.approval < temper.angry;
        for mood in self.moods.values_mut() {
            mood.months += 1;
        }
        for (district, _) in districts.iter().filter(|it| is_angry(&it.1)) {
            self.moods.entry(*district).or_insert(Mood {
                months: 1,
                calm_until: 0,
            });
        }
        self.moods.retain(|&district, mood| {
            if !opinion_of(district).is_some_and(|it| is_angry(&it)) {
                mood.months = 0;
            }
            if mood.calm_until <= tick {
                mood.calm_until = 0;
            }
            *mood != Mood::default()
        });
        if self.march.is_some() {
            return None;
        }

        let ready = districts.iter().filter(|(district, opinion)| {
            let mood = self.moods.get(district).copied().unwrap_or_default();
            let is_betrayed = betrayed == Some(*district)
                && opinion.adults >= FEWEST_ADULTS
                && opinion.approval < FORGIVING;
            let is_calm = mood.calm_until > tick || self.talks.contains_key(district);
            !is_calm && (is_betrayed || mood.months >= temper.patience)
        });
        let most = ready.reduce(|most, it| {
            if opponents(&it.1) > opponents(&most.1) {
                it
            } else {
                most
            }
        });
        let (district, opinion) = *most?;
        let march = March {
            district,
            about: worst(&opinion),
            approval: opinion.approval,
            people: f64::max(1.0, round(opponents(&opinion) * MARCHING)) as u64,
            until: tick + MARCH_TICKS,
        };
        self.moods.insert(
            district,
            Mood {
                months: 0,
                calm_until: tick + CALM_TICKS,
            },
        );
        self.march = Some(march);
        self.march
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opinion::Judgment;

    const NEVER: [u64; 0] = [];

    fn opinion(adults: f64, approval: f64) -> Opinion {
        let mut judgments = [Judgment::default(); 10];
        judgments[Concern::Parks as usize] = Judgment {
            importance: 0.4,
            satisfaction: 0.1,
        };
        Opinion {
            adults,
            approval,
            votes_for: 0.0,
            votes_against: 0.0,
            judgments,
        }
    }

    /// Reviews months until one, and returns the ticks when marches began.
    fn pass(
        protests: &mut Protests,
        months: std::ops::RangeInclusive<u64>,
        of: &[(usize, Opinion)],
    ) -> Vec<u64> {
        let ticks = months.map(|it| it * TICKS_PER_MONTH);
        ticks
            .filter(|&it| protests.review(it, of, None, USUAL).is_some())
            .collect()
    }

    #[test]
    fn a_district_marches_once_it_was_angry_for_three_months() {
        let mut protests = Protests::default();
        let of = [(0, opinion(100.0, 0.3)), (2, opinion(200.0, 0.2))];
        assert_eq!(pass(&mut protests, 1..=2, &of), NEVER);
        assert_eq!(protests.angriest(), Some((0, 2)));
        assert_eq!(pass(&mut protests, 3..=3, &of), [150]);
        let march = March {
            district: 2,
            about: Concern::Parks,
            people: 32,
            approval: 0.2,
            until: 250,
        };
        assert_eq!(
            protests.march(),
            Some(march),
            "where most are against the mayor"
        );

        let mut calmer = Protests::default();
        pass(&mut calmer, 1..=2, &of);
        pass(&mut calmer, 3..=3, &[(2, opinion(200.0, 0.4))]);
        assert_eq!(pass(&mut calmer, 4..=5, &of), NEVER, "it starts again");
        let few = [(0, opinion(49.0, 0.0))];
        assert_eq!(pass(&mut Protests::default(), 1..=9, &few), NEVER);
    }

    #[test]
    fn a_district_rests_after_a_march() {
        let mut protests = Protests::default();
        let of = [(0, opinion(100.0, 0.1))];
        assert_eq!(pass(&mut protests, 1..=22, &of), [150, 550, 950]);
        let outcomes: Vec<_> = protests
            .remembered()
            .iter()
            .map(|it| (it.tick, it.outcome))
            .collect();
        assert_eq!(outcomes, [250, 650, 1050].map(|it| (it, Outcome::Waited)));
        assert_eq!(protests.swing_in(0), 3.0 * swing(Outcome::Waited));
        assert_eq!(protests.swing_in(1), 0.0);
    }

    #[test]
    fn a_broken_promise_brings_people_out_at_once() {
        let of = [(0, opinion(100.0, 0.45)), (1, opinion(100.0, 0.55))];
        let review = |betrayed| Protests::default().review(50, &of, betrayed, USUAL);
        assert_eq!(review(None), None);
        assert_eq!(review(Some(0)).unwrap().district, 0);
        assert_eq!(review(Some(1)), None, "most there forgive it");
    }

    #[test]
    fn after_talks_people_expect_that_it_gets_better() {
        let marching = || {
            let mut protests = Protests::default();
            pass(&mut protests, 1..=3, &[(0, opinion(100.0, 0.3))]);
            protests
        };
        assert_eq!(Protests::default().talk(1), Err(ProtestRefusal::NoMarch));
        assert_eq!(Protests::default().clear(1), Err(ProtestRefusal::NoMarch));
        let mut kept = marching();
        kept.talk(160).unwrap();
        assert_eq!((kept.march(), kept.talks()[&0].until), (None, 600));
        let mut broken = kept.clone();
        pass(&mut kept, 4..=6, &[(0, opinion(100.0, 0.34))]);
        assert_eq!(kept.remembered(), []);
        pass(&mut kept, 7..=7, &[(0, opinion(100.0, 0.35))]);
        assert_eq!(kept.remembered()[0].outcome, Outcome::Kept);
        assert!(kept.swing_in(0) > 0.0);

        pass(&mut broken, 4..=11, &[(0, opinion(100.0, 0.3))]);
        assert_eq!(broken.remembered(), [], "there is time left");
        let of = [(0, opinion(100.0, 0.3))];
        assert_eq!(
            pass(&mut broken, 12..=12, &of),
            [600],
            "and they march again"
        );
        assert_eq!(broken.remembered()[0].outcome, Outcome::Broken);

        let mut cleared = marching();
        cleared.clear(160).unwrap();
        let mut waited = marching();
        pass(&mut waited, 4..=5, &of);
        let [broken, cleared, waited] = [broken, cleared, waited].map(|it| it.swing_in(0));
        assert!(broken < cleared && cleared < waited && waited < 0.0);
    }

    #[test]
    fn a_march_ends_without_consequences_if_nobody_is_left() {
        let mut protests = Protests::default();
        pass(&mut protests, 1..=3, &[(0, opinion(100.0, 0.3))]);
        pass(&mut protests, 4..=11, &[]);
        assert_eq!(protests, Protests::default());
    }

    #[test]
    fn saves_with_impossible_protests_are_refused() {
        let mut protests = Protests::default();
        pass(
            &mut protests,
            1..=3,
            &[(0, opinion(100.0, 0.3)), (1, opinion(90.0, 0.3))],
        );
        protests.talk(160).unwrap();
        pass(
            &mut protests,
            4..=4,
            &[(0, opinion(100.0, 0.3)), (1, opinion(90.0, 0.3))],
        );
        let saved = protests.saved().unwrap();
        let load =
            |saved: &SavedProtests, districts| Protests::load(Some(saved.clone()), 210, districts);
        assert_eq!(load(&saved, 2), Ok(protests.clone()));
        assert_eq!(
            load(&saved, 1),
            Err(Invalid("protests")),
            "no such district"
        );
        let refuses = |change: &dyn Fn(&mut SavedProtests)| {
            let mut other = saved.clone();
            change(&mut other);
            assert_ne!(other, saved);
            assert_eq!(load(&other, 2), Err(Invalid("protests")), "{other:?}");
        };
        refuses(&|it| it.march.as_mut().unwrap().district = 0);
        refuses(&|it| it.march.as_mut().unwrap().people = 0);
        refuses(&|it| it.march.as_mut().unwrap().approval = -0.1);
        refuses(&|it| it.march.as_mut().unwrap().until = 200);
        refuses(&|it| it.march.as_mut().unwrap().until = 299);
        refuses(&|it| it.march.as_mut().unwrap().until = 350);
        refuses(&|it| it.moods.push(it.moods[0]));
        refuses(&|it| it.moods[0].months = 5);
        refuses(&|it| it.moods[0].calm_until = 650);
        refuses(&|it| it.moods[1].calm_until = 0);
        refuses(&|it| it.talks.push(it.talks[0]));
        refuses(&|it| it.talks[0].target = 1.5);
        refuses(&|it| it.talks[0].until = 700);
        let ago = |tick| SavedOutcome {
            district: 1,
            tick,
            outcome: Outcome::Waited,
        };
        refuses(&|it| it.remembered = vec![ago(211)]);
        refuses(&|it| it.remembered = vec![ago(200), ago(100)]);
    }
}
