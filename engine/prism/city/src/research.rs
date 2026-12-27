//! Research at the college: what is found out adds up, is slowly forgotten, and helps
//! factories.

pub use prism_domain::research::Effort;
use prism_domain::research::SavedResearch;
use prism_world::js_math::clamp01;

pub const EFFORTS: [Effort; 4] = [Effort::None, Effort::Small, Effort::Large, Effort::Leading];
/// How much more factories make if a city knows all that it can.
pub const BOOST: f64 = 0.08;
/// The share of what is known that is out of date after a month.
const FORGOTTEN: f64 = 0.02;
/// Less than this is as good as nothing.
const LEAST: f64 = 0.001;

/// Saved research that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidResearch;

/// There is no college where it could happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoCollege;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Research {
    effort: Effort,
    /// From 0 to 1.
    knowledge: f64,
}

/// What it costs in a month.
pub fn price(effort: Effort) -> f64 {
    match effort {
        Effort::None => 0.0,
        Effort::Small => 1_500.0,
        Effort::Large => 4_000.0,
        Effort::Leading => 9_000.0,
    }
}

/// How much is known after many years of the same effort, from 0 to 1.
pub fn in_the_end(effort: Effort) -> f64 {
    match effort {
        Effort::None => 0.0,
        Effort::Small => 0.3,
        Effort::Large => 0.65,
        Effort::Leading => 1.0,
    }
}

/// How much more factories make with so much knowledge, from 1.
pub fn boost(knowledge: f64) -> f64 {
    1.0 + BOOST * clamp01(knowledge)
}

impl Research {
    pub(crate) fn load(
        saved: Option<SavedResearch>,
        has_college: bool,
    ) -> Result<Self, InvalidResearch> {
        let Some(SavedResearch { effort, knowledge }) = saved else {
            return Ok(Self::default());
        };
        let research = Self { effort, knowledge };
        let is_known = knowledge == 0.0 || (LEAST..=1.0).contains(&knowledge);
        let is_valid =
            is_known && (has_college || effort == Effort::None) && research != Self::default();
        is_valid.then_some(research).ok_or(InvalidResearch)
    }

    pub(crate) fn saved(&self) -> Option<SavedResearch> {
        let Self { effort, knowledge } = *self;
        (*self != Self::default()).then_some(SavedResearch { effort, knowledge })
    }

    pub fn effort(&self) -> Effort {
        self.effort
    }

    /// From 0 to 1.
    pub fn knowledge(&self) -> f64 {
        self.knowledge
    }

    pub(crate) fn fund(&mut self, effort: Effort) {
        self.effort = effort;
    }

    /// The end of a month. Returns what it cost.
    pub(crate) fn pass_month(&mut self) -> f64 {
        let step = in_the_end(self.effort) - self.knowledge;
        self.knowledge = clamp01(self.knowledge + FORGOTTEN * step);
        if self.knowledge < LEAST {
            self.knowledge = 0.0;
        }
        price(self.effort)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(months: usize, mut research: Research) -> Research {
        for _ in 0..months {
            research.pass_month();
        }
        research
    }

    fn with(effort: Effort) -> Research {
        Research {
            effort,
            knowledge: 0.0,
        }
    }

    #[test]
    fn knowledge_grows_with_the_effort_and_is_slowly_forgotten() {
        let known = EFFORTS.map(|it| after(12, with(it)).knowledge);
        assert_eq!(known[0], 0.0);
        assert!(known.is_sorted_by(|a, b| a < b), "{known:?}");
        let mut research = after(1_000, with(Effort::Large));
        assert!((research.knowledge - in_the_end(Effort::Large)).abs() < 1e-6);
        research.fund(Effort::None);
        let year = after(12, research);
        assert!(year.knowledge > 0.7 * research.knowledge);
        assert_eq!(after(1_000, research), Research::default());
        assert_eq!(boost(0.0), 1.0);
        assert!((boost(1.0) - 1.08).abs() < 1e-12);
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |effort, knowledge, has_college| {
            Research::load(Some(SavedResearch { effort, knowledge }), has_college)
        };
        for (effort, knowledge) in [(Effort::Small, 0.0), (Effort::None, 0.2)] {
            let research = load(effort, knowledge, true).unwrap();
            assert_eq!(Research::load(research.saved(), true), Ok(research));
        }
        assert!(load(Effort::None, 0.2, false).is_ok());
        assert_eq!(Research::load(None, false), Ok(Research::default()));
        assert_eq!(Research::default().saved(), None);
        for (effort, knowledge, has_college) in [
            (Effort::Small, 0.2, false),
            (Effort::None, 0.0, true),
            (Effort::Small, 1.1, true),
            (Effort::Small, 0.0001, true),
            (Effort::Small, f64::NAN, true),
        ] {
            assert_eq!(load(effort, knowledge, has_college), Err(InvalidResearch));
        }
    }
}
