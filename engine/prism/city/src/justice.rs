//! What follows for people whom the police caught: a warning, prison, or work and training.
//! How many are where decides how much crime there is.

use prism_domain::justice::SavedJustice;
use prism_world::js_math::clamp01;

pub use prism_domain::justice::Sentence;

/// How many people are caught for each crime to which the police came.
pub const CAUGHT: f64 = 0.5;
/// The share of those in prison who come out in a month.
const PRISON_ENDS: f64 = 1.0 / 12.0;
/// The share of those in training who finish in a month.
const TRAINING_ENDS: f64 = 1.0 / 6.0;
/// The share of prisoners who come out worse than before.
pub const MADE_WORSE: f64 = 0.3;
/// The share of those in training who find a better life if there is work for everyone.
pub const FINDS_WORK: f64 = 0.7;
// The share of these who move away in a month, or live as others do.
const SETTLED_LEAVE: f64 = 1.0 / 36.0;
const BITTER_LEAVE: f64 = 1.0 / 18.0;

/// What somebody in prison costs in a month.
pub const PRISON_COST: f64 = 600.0;
/// What somebody in training costs in a month.
pub const TRAINING_COST: f64 = 200.0;

// How much crime somebody prevents, compared to a prisoner.
const BY_TRAINED: f64 = 0.3;
const BY_SETTLED: f64 = 0.6;
const BY_BITTER: f64 = -0.6;
/// The share of residents who do most of the crimes.
const OFFENDERS: f64 = 0.01;
/// What of all crimes goes away if none of them can do any.
const MOST_PREVENTED: f64 = 0.4;
/// How much more crime there can be at most, for the same reasons.
const MOST_ADDED: f64 = 0.2;

/// Saved justice that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidJustice;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Justice {
    now: SavedJustice,
}

impl Justice {
    pub(crate) fn load(saved: Option<SavedJustice>) -> Result<Self, InvalidJustice> {
        let now = saved.unwrap_or_default();
        let numbers = [now.held, now.trained, now.settled, now.bitter, now.owed];
        if numbers.iter().any(|it| !it.is_finite() || *it < 0.0) {
            return Err(InvalidJustice);
        }
        Ok(Self { now })
    }

    pub(crate) fn saved(&self) -> Option<SavedJustice> {
        (*self != Self::default()).then_some(self.now)
    }

    pub fn sentence(&self) -> Sentence {
        self.now.sentence
    }

    pub fn held(&self) -> f64 {
        self.now.held
    }

    pub fn trained(&self) -> f64 {
        self.now.trained
    }

    pub fn settled(&self) -> f64 {
        self.now.settled
    }

    pub fn bitter(&self) -> f64 {
        self.now.bitter
    }

    /// What the treasury has not paid yet.
    pub fn owed(&self) -> f64 {
        self.now.owed
    }

    /// What those who are in prison and in training now cost in a month.
    pub fn cost(&self) -> f64 {
        self.now.held * PRISON_COST + self.now.trained * TRAINING_COST
    }

    /// Those who were sentenced before stay where they are.
    pub(crate) fn choose(&mut self, sentence: Sentence) {
        self.now.sentence = sentence;
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.now.owed)
    }

    /// The police came in time to so many crimes.
    pub(crate) fn judge(&mut self, crimes: u32) {
        let caught = f64::from(crimes) * CAUGHT;
        match self.now.sentence {
            Sentence::Warning => {}
            Sentence::Prison => self.now.held += caught,
            Sentence::Training => self.now.trained += caught,
        }
    }

    /// The end of a month. `unemployed` is the share of workers without work.
    pub(crate) fn advance(&mut self, unemployed: f64) {
        let now = &mut self.now;
        now.owed += now.held * PRISON_COST + now.trained * TRAINING_COST;
        let (freed, done) = (now.held * PRISON_ENDS, now.trained * TRAINING_ENDS);
        now.held -= freed;
        now.trained -= done;
        now.settled +=
            done * FINDS_WORK * (1.0 - clamp01(unemployed)) - now.settled * SETTLED_LEAVE;
        now.bitter += freed * MADE_WORSE - now.bitter * BITTER_LEAVE;
    }

    /// How many crimes there are for each one that there would be with warnings only.
    pub fn crime(&self, residents: f64) -> f64 {
        let now = &self.now;
        let away =
            now.held + now.trained * BY_TRAINED + now.settled * BY_SETTLED + now.bitter * BY_BITTER;
        if residents <= 0.0 || away == 0.0 {
            return 1.0;
        }
        let change = away / (residents * OFFENDERS) * MOST_PREVENTED;
        1.0 - change.clamp(-MOST_ADDED, MOST_PREVENTED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESIDENTS: f64 = 20_000.0;

    /// After some months with twenty crimes each.
    fn after(sentence: Sentence, months: u32, unemployed: f64) -> Justice {
        let mut justice = Justice::default();
        justice.choose(sentence);
        for _ in 0..months {
            justice.judge(20);
            justice.advance(unemployed);
        }
        justice
    }

    #[test]
    fn a_warning_changes_nothing() {
        let justice = after(Sentence::Warning, 12, 0.0);
        assert_eq!(justice, Justice::default());
        assert_eq!(justice.saved(), None);
        assert_eq!(justice.crime(RESIDENTS), 1.0);
        assert_eq!(justice.crime(0.0), 1.0);
    }

    #[test]
    fn prison_helps_at_once_and_training_costs_less() {
        let prison = after(Sentence::Prison, 3, 0.05);
        let training = after(Sentence::Training, 3, 0.05);
        assert!(prison.crime(RESIDENTS) < training.crime(RESIDENTS));
        assert!(training.crime(RESIDENTS) < 1.0);
        assert!(training.owed() < prison.owed() / 2.0);
    }

    #[test]
    fn what_training_does_lasts_and_what_prison_does_turns_around() {
        let mut both = [Sentence::Prison, Sentence::Training].map(|it| after(it, 24, 0.05));
        for justice in &mut both {
            justice.choose(Sentence::Warning);
            for _ in 0..36 {
                justice.judge(20);
                justice.advance(0.05);
            }
        }
        let [prison, training] = both.map(|it| it.crime(RESIDENTS));
        assert!(prison > 1.0, "{prison}");
        assert!(training < 0.95, "{training}");
    }

    #[test]
    fn training_helps_more_where_there_is_work() {
        let [good, bad] = [0.0, 0.4].map(|it| after(Sentence::Training, 24, it));
        assert!(good.settled() > bad.settled() * 1.5);
        assert!(good.crime(RESIDENTS) < bad.crime(RESIDENTS));
    }

    #[test]
    fn crime_stays_within_its_limits() {
        assert_eq!(
            after(Sentence::Prison, 24, 0.0).crime(10.0),
            1.0 - MOST_PREVENTED
        );
        let bitter = SavedJustice {
            bitter: 1_000.0,
            ..SavedJustice::default()
        };
        let justice = Justice::load(Some(bitter)).unwrap();
        assert_eq!(justice.crime(10.0), 1.0 + MOST_ADDED);
    }
}
