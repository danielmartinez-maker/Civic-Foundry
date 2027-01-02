//! Research at the college: what is found out adds up, is slowly forgotten, and helps
//! factories.

use crate::Invalid;
use prism_domain::compat::city_save::MUNICIPAL_MONTH_TICKS;
use prism_domain::research::SavedResearch;
pub use prism_domain::research::{ClinicalStudy, Effort, PrivateContract};
use prism_world::js_math::clamp01;
use serde::{Deserialize, Serialize};

pub const EFFORTS: [Effort; 4] = [Effort::None, Effort::Small, Effort::Large, Effort::Leading];
/// How much more factories make if a city knows all that it can.
pub const BOOST: f64 = 0.08;
/// The share of what is known that is out of date after a month.
const FORGOTTEN: f64 = 0.02;
/// Less than this is as good as nothing.
const LEAST: f64 = 0.001;

/// There is no college where it could happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoCollege;

/// One public disclosure per milestone, in this order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PatentStage {
    WorkshopMethods,
    PrecisionTooling,
    ProcessEngineering,
}

pub const PATENT_STAGES: [PatentStage; 3] = [
    PatentStage::WorkshopMethods,
    PatentStage::PrecisionTooling,
    PatentStage::ProcessEngineering,
];

pub const PATENT_FILING: &str = "Research patent filing";
/// Twenty simulated years; expiration does not destroy published knowledge.
pub const PATENT_TERM: u64 = 20 * 12 * MUNICIPAL_MONTH_TICKS;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatentTerms {
    pub label: &'static str,
    pub threshold: f64,
    pub fee: f64,
    pub floor: f64,
}

impl PatentStage {
    pub fn terms(self) -> PatentTerms {
        let (label, threshold, fee, floor) = match self {
            Self::WorkshopMethods => ("Workshop methods", 0.25, 1_500.0, 0.05),
            Self::PrecisionTooling => ("Precision tooling", 0.50, 4_000.0, 0.10),
            Self::ProcessEngineering => ("Process engineering", 0.75, 9_000.0, 0.15),
        };
        PatentTerms {
            label,
            threshold,
            fee,
            floor,
        }
    }
}

pub fn patent_remaining(filed_at: u64, now: u64) -> u64 {
    PATENT_TERM.saturating_sub(now.saturating_sub(filed_at))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatentRefusal {
    NoCollege,
    AlreadyFiled,
    OutOfOrder,
    Knowledge,
    SameTick,
    InsufficientFunds,
}

pub const CLINICAL_STUDY_POSTING: &str = "Clinical research review";
pub const MAX_CLINICAL_CASES: u64 = 20;

impl ClinicalQuote {
    pub fn fee_for(cases: u64) -> f64 {
        500.0 + 50.0 * cases as f64
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClinicalQuote {
    pub cases: u64,
    pub fee: f64,
    /// Earned share of total knowledge, not percentage of the whole economy.
    pub gain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClinicalRefusal {
    NoHospital,
    NoCollege,
    NotFunded,
    NoStaffedBeds,
    NoInpatients,
    AlreadyThisMonth,
    NoGap,
    TooSmall,
    InsufficientFunds,
    ChangedQuote,
}

pub const MAX_PRIVATE_RESEARCH_STAFF: u32 = 16;

pub fn private_research_fee(staff: u32) -> i64 {
    i64::from(staff) * 50
}

#[derive(Clone, Debug, PartialEq)]
pub struct PrivateResearchQuote {
    pub firm_id: String,
    pub staff: u32,
    pub fee_cents: i64,
    pub reserve_cents: i64,
    pub gain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivateResearchRefusal {
    NoCollege,
    NoManufacturer,
    CashReserve,
    AccountingLimit,
    NotFunded,
    AlreadyThisMonth,
    NoGap,
    ChangedQuote,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Research {
    effort: Effort,
    /// From 0 to 1.
    knowledge: f64,
    patents: [Option<u64>; 3],
    clinical_study: Option<ClinicalStudy>,
    private_contract: Option<PrivateContract>,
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
        tick: u64,
    ) -> Result<Self, Invalid> {
        let Some(SavedResearch {
            effort,
            knowledge,
            patents,
            clinical_study,
            private_contract,
        }) = saved
        else {
            return Ok(Self::default());
        };
        let research = Self {
            effort,
            knowledge,
            patents,
            clinical_study,
            private_contract,
        };
        let count = patents.iter().flatten().count();
        let valid_patents = patents[..count].iter().all(Option::is_some)
            && patents.iter().flatten().all(|at| *at > 0 && *at <= tick)
            && patents.iter().flatten().is_sorted_by(|a, b| a < b);
        let is_known = knowledge == 0.0 || (LEAST..=1.0).contains(&knowledge);
        let valid_study = clinical_study.is_none_or(|record| {
            record.tick > 0
                && record.tick <= tick
                && (1..=MAX_CLINICAL_CASES).contains(&record.cases)
        });
        let valid_contract = private_contract.is_none_or(|record| {
            record.tick > 0
                && record.tick <= tick
                && (1..=MAX_PRIVATE_RESEARCH_STAFF).contains(&record.staff)
                && record.fee_cents == private_research_fee(record.staff)
        });
        let is_valid = is_known
            && valid_contract
            && valid_study
            && valid_patents
            && knowledge >= research.published_floor()
            && (has_college || effort == Effort::None)
            && research != Self::default();
        is_valid.then_some(research).ok_or(Invalid("research"))
    }

    pub(crate) fn saved(&self) -> Option<SavedResearch> {
        let Self {
            effort,
            knowledge,
            patents,
            clinical_study,
            private_contract,
        } = *self;
        (*self != Self::default()).then_some(SavedResearch {
            effort,
            knowledge,
            patents,
            clinical_study,
            private_contract,
        })
    }

    pub fn effort(&self) -> Effort {
        self.effort
    }

    /// From 0 to 1.
    pub fn knowledge(&self) -> f64 {
        self.knowledge
    }

    pub fn patents(&self) -> impl DoubleEndedIterator<Item = (PatentStage, u64)> {
        PATENT_STAGES
            .into_iter()
            .zip(self.patents)
            .filter_map(|(stage, at)| at.map(|tick| (stage, tick)))
    }

    pub fn patent_filed_at(&self, stage: PatentStage) -> Option<u64> {
        self.patents[stage as usize]
    }

    pub fn next_patent(&self) -> Option<PatentStage> {
        PATENT_STAGES
            .into_iter()
            .find(|stage| self.patent_filed_at(*stage).is_none())
    }

    pub fn published_floor(&self) -> f64 {
        self.patents()
            .next_back()
            .map_or(0.0, |(stage, _)| stage.terms().floor)
    }

    pub(crate) fn patent_quote(&self, stage: PatentStage, tick: u64) -> Result<f64, PatentRefusal> {
        if self.patent_filed_at(stage).is_some() {
            return Err(PatentRefusal::AlreadyFiled);
        }
        if self.next_patent() != Some(stage) {
            return Err(PatentRefusal::OutOfOrder);
        }
        let terms = stage.terms();
        if self.knowledge < terms.threshold {
            return Err(PatentRefusal::Knowledge);
        }
        if tick == 0 || self.patents().next_back().is_some_and(|(_, at)| at >= tick) {
            return Err(PatentRefusal::SameTick);
        }
        Ok(terms.fee)
    }

    /// Called only after the quote was accepted and Treasury posted the fee.
    pub(crate) fn file_patent(&mut self, stage: PatentStage, tick: u64) {
        debug_assert!(self.patent_quote(stage, tick).is_ok());
        self.patents[stage as usize] = Some(tick);
    }

    pub fn clinical_study(&self) -> Option<ClinicalStudy> {
        self.clinical_study
    }

    pub(crate) fn clinical_quote(
        &self,
        tick: u64,
        cases: u64,
    ) -> Result<ClinicalQuote, ClinicalRefusal> {
        debug_assert!((1..=MAX_CLINICAL_CASES).contains(&cases));
        if self.effort == Effort::None {
            return Err(ClinicalRefusal::NotFunded);
        }
        if tick == 0
            || self.clinical_study.is_some_and(|record| {
                record.tick / MUNICIPAL_MONTH_TICKS >= tick / MUNICIPAL_MONTH_TICKS
            })
        {
            return Err(ClinicalRefusal::AlreadyThisMonth);
        }
        let gap = in_the_end(self.effort) - self.knowledge;
        let gain = gap * 0.01 * cases as f64 / MAX_CLINICAL_CASES as f64;
        if gap <= 0.0 || self.knowledge + gain <= self.knowledge {
            return Err(ClinicalRefusal::NoGap);
        }
        if self.knowledge + gain < LEAST {
            return Err(ClinicalRefusal::TooSmall);
        }
        Ok(ClinicalQuote {
            cases,
            fee: ClinicalQuote::fee_for(cases),
            gain,
        })
    }

    /// Only called after the city revalidated the quote and Treasury paid the fee.
    pub(crate) fn complete_clinical_study(&mut self, tick: u64, quote: ClinicalQuote) {
        debug_assert_eq!(self.clinical_quote(tick, quote.cases), Ok(quote));
        self.knowledge += quote.gain;
        self.clinical_study = Some(ClinicalStudy {
            tick,
            cases: quote.cases,
        });
    }

    pub fn private_contract(&self) -> Option<PrivateContract> {
        self.private_contract
    }

    pub(crate) fn private_gain(
        &self,
        tick: u64,
        staff: u32,
    ) -> Result<f64, PrivateResearchRefusal> {
        if self.effort == Effort::None {
            return Err(PrivateResearchRefusal::NotFunded);
        }
        if tick == 0
            || self.private_contract.is_some_and(|record| {
                record.tick / MUNICIPAL_MONTH_TICKS >= tick / MUNICIPAL_MONTH_TICKS
            })
        {
            return Err(PrivateResearchRefusal::AlreadyThisMonth);
        }
        let gap = in_the_end(self.effort) - self.knowledge;
        let gain = gap * 0.005 * f64::from(staff) / f64::from(MAX_PRIVATE_RESEARCH_STAFF);
        if gap <= 0.0 || self.knowledge + gain < LEAST || self.knowledge + gain <= self.knowledge {
            return Err(PrivateResearchRefusal::NoGap);
        }
        Ok(gain)
    }

    pub(crate) fn complete_private_contract(&mut self, tick: u64, quote: &PrivateResearchQuote) {
        debug_assert_eq!(self.private_gain(tick, quote.staff), Ok(quote.gain));
        self.knowledge += quote.gain;
        self.private_contract = Some(PrivateContract {
            tick,
            staff: quote.staff,
            fee_cents: quote.fee_cents,
        });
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
        self.knowledge = self.knowledge.max(self.published_floor());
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
            ..Research::default()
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
            Research::load(
                Some(SavedResearch {
                    effort,
                    knowledge,
                    ..SavedResearch::default()
                }),
                has_college,
                0,
            )
        };
        for (effort, knowledge) in [(Effort::Small, 0.0), (Effort::None, 0.2)] {
            let research = load(effort, knowledge, true).unwrap();
            assert_eq!(Research::load(research.saved(), true, 0), Ok(research));
        }
        assert!(load(Effort::None, 0.2, false).is_ok());
        assert_eq!(Research::load(None, false, 0), Ok(Research::default()));
        assert_eq!(Research::default().saved(), None);
        for (effort, knowledge, has_college) in [
            (Effort::Small, 0.2, false),
            (Effort::None, 0.0, true),
            (Effort::Small, 1.1, true),
            (Effort::Small, 0.0001, true),
            (Effort::Small, f64::NAN, true),
        ] {
            assert_eq!(
                load(effort, knowledge, has_college),
                Err(Invalid("research"))
            );
        }
    }
}
