//! Permits to build, and how long they take.

use crate::Invalid;
use std::collections::{BTreeMap, HashSet};

use prism_domain::cadastre::id_order::id_key;
use prism_domain::js_math::round;
use prism_domain::property::{SavedApproval, SavedPermit, SavedPlanning};

use super::are_counts;
use crate::building_types::{Definition, Intensity};
use crate::policy::Policy;
use crate::zones::ZoneKind;

const CONCEPT_TICKS: i64 = 5;
const ZONING_TICKS: i64 = 10;
/// The hearing for a building that is larger than zoning wants, or for all if the city
/// asks the neighbors.
const HEARING_TICKS: i64 = 60;
const REVIEW_TICKS: f64 = 30.0;
const PERMIT_TICKS: f64 = 10.0;
const VALID_TICKS: i64 = 500;

/// How far a permit is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stage {
    Concept,
    Zoning,
    Variance,
    PlanningReview,
    Permit,
    /// Decided. Whoever gets a loan can build.
    Financing,
}

/// Why a one-time hearing cannot be scheduled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteHearingRefusal {
    Stale,
    AlreadyHeard,
    TooLate,
    NotOrdinary,
    NoNeighbor,
    Overflow,
}

/// How the city decides about a project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Procedure {
    /// It asks the neighbors.
    pub has_hearing: bool,
    /// It takes half of the time.
    pub has_deadline: bool,
    /// It already wants large buildings there, so nobody has to ask for an exception.
    pub is_dense: bool,
}

fn stage(permit: &SavedPermit, tick: i64) -> Stage {
    if tick < permit.filed_tick + CONCEPT_TICKS {
        Stage::Concept
    } else if tick < permit.zoning_tick {
        if permit.variance {
            Stage::Variance
        } else {
            Stage::Zoning
        }
    } else if tick < permit.review_tick {
        Stage::PlanningReview
    } else if tick < permit.permit_tick {
        Stage::Permit
    } else {
        Stage::Financing
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Permits {
    /// By place and kind of building.
    requests: BTreeMap<String, SavedPermit>,
    /// By award, until the developer has the money back.
    approvals: BTreeMap<String, SavedApproval>,
    filed: i64,
    variances: i64,
    expired: i64,
    started: i64,
    financing_failed: i64,
}

fn key(place: &str, kind: &Definition) -> String {
    format!("{place}|{}", kind.id)
}

impl Permits {
    pub fn load(saved: SavedPlanning) -> Result<Self, Invalid> {
        let counts = [
            saved.filed,
            saved.variances,
            saved.expired,
            saved.started,
            saved.financing_failed,
        ];
        let count = saved.entitlements.len();
        let approval_count = saved.approvals.len();
        let are_valid = saved.entitlements.iter().all(is_valid)
            && saved.approvals.iter().all(|it| {
                let ticks = [it.filed_tick, it.permit_tick, it.start_tick];
                !it.award_id.is_empty() && ticks.is_sorted() && are_counts(ticks)
            });
        let requests: BTreeMap<_, _> = saved
            .entitlements
            .into_iter()
            .map(|permit| (permit.key.clone(), permit))
            .collect();
        let approvals: BTreeMap<_, _> = saved
            .approvals
            .into_iter()
            .map(|approval| (approval.award_id.clone(), approval))
            .collect();
        let is_valid = are_valid
            && requests.len() == count
            && approvals.len() == approval_count
            && are_counts(counts)
            && saved.variances <= saved.filed
            && saved.started + saved.expired + count as i64 <= saved.filed;
        is_valid
            .then_some(Self {
                requests,
                approvals,
                filed: saved.filed,
                variances: saved.variances,
                expired: saved.expired,
                started: saved.started,
                financing_failed: saved.financing_failed,
            })
            .ok_or(Invalid("property"))
    }

    pub fn saved(&self) -> SavedPlanning {
        let mut entitlements: Vec<_> = self.requests.values().cloned().collect();
        entitlements.sort_by_cached_key(|permit| id_key(&permit.key));
        let mut approvals: Vec<_> = self.approvals.values().cloned().collect();
        approvals.sort_by_cached_key(|approval| id_key(&approval.award_id));
        SavedPlanning {
            entitlements,
            approvals,
            filed: self.filed,
            variances: self.variances,
            expired: self.expired,
            started: self.started,
            financing_failed: self.financing_failed,
        }
    }

    /// The permit of an award, until the developer has the money back.
    pub fn approval(&self, award: &str) -> Option<&SavedApproval> {
        self.approvals.get(award)
    }

    pub(crate) fn request_by_key(&self, key: &str) -> Option<&SavedPermit> {
        self.requests.get(key)
    }

    pub(crate) fn site_hearing_candidates(
        &self,
        now: i64,
    ) -> impl Iterator<Item = (&SavedPermit, i64)> {
        self.requests
            .values()
            .filter_map(move |permit| Some((permit, hearing_delay(permit, now).ok()?)))
    }

    /// Recorded hearings cannot occur after the city was saved.
    pub(crate) fn site_hearings_at(&self, now: i64) -> bool {
        self.requests
            .values()
            .all(|permit| permit.site_hearing_tick.is_none_or(|tick| tick <= now))
    }

    /// Extend the existing permit, preserving its filing pace. Nothing mutates on refusal.
    pub(crate) fn schedule_site_hearing(
        &mut self,
        key: &str,
        filed: i64,
        now: i64,
    ) -> Result<i64, SiteHearingRefusal> {
        let permit = self
            .requests
            .get_mut(key)
            .ok_or(SiteHearingRefusal::Stale)?;
        if permit.filed_tick != filed {
            return Err(SiteHearingRefusal::Stale);
        }
        let delay = hearing_delay(permit, now)?;
        let [Some(zoning), Some(review), Some(decision), Some(expiry)] = [
            permit.zoning_tick.checked_add(delay),
            permit.review_tick.checked_add(delay),
            permit.permit_tick.checked_add(delay),
            permit.expires_tick.checked_add(delay),
        ] else {
            return Err(SiteHearingRefusal::Overflow);
        };
        if !are_counts([zoning, review, decision, expiry]) {
            return Err(SiteHearingRefusal::Overflow);
        }
        permit.zoning_tick = zoning;
        permit.review_tick = review;
        permit.permit_tick = decision;
        permit.expires_tick = expiry;
        permit.site_hearing_tick = Some(now);
        Ok(delay)
    }

    /// How many requests are at each stage, in the order of `Stage`.
    pub fn by_stage(&self, tick: i64) -> [i64; 6] {
        let mut counts = [0; 6];
        for permit in self.requests.values() {
            counts[stage(permit, tick) as usize] += 1;
        }
        counts
    }

    /// How many projects ever asked for a permit.
    pub fn filed(&self) -> i64 {
        self.filed
    }

    /// Drops permits that nobody used in time.
    pub fn expire(&mut self, tick: i64) {
        let before = self.requests.len();
        self.requests.retain(|_, permit| tick < permit.expires_tick);
        self.expired += (before - self.requests.len()) as i64;
    }

    /// How far the permit for a building is. Asks for one if nobody has.
    pub fn stage(
        &mut self,
        place: &str,
        kind: &'static Definition,
        tick: i64,
        policy: &Policy,
        procedure: Procedure,
    ) -> Stage {
        let key = key(place, kind);
        if let Some(permit) = self.requests.get(&key) {
            return stage(permit, tick);
        }
        let permit = request(place, kind, tick, policy, procedure);
        self.filed += 1;
        self.variances += i64::from(permit.variance);
        let first = stage(&permit, tick);
        self.requests.insert(key, permit);
        first
    }

    /// Uses the permit for a building that has a loan.
    pub fn start(&mut self, place: &str, kind: &Definition, award_id: &str, tick: i64) {
        if let Some(permit) = self.requests.remove(&key(place, kind)) {
            let approval = SavedApproval {
                award_id: award_id.into(),
                key: permit.key,
                variance: permit.variance,
                filed_tick: permit.filed_tick,
                permit_tick: permit.permit_tick,
                start_tick: tick,
            };
            self.approvals.insert(award_id.into(), approval);
            self.started += 1;
        }
    }

    pub fn note_failed_loan(&mut self) {
        self.financing_failed += 1;
    }

    /// Forgets projects that have ended.
    pub fn keep_awards(&mut self, awards: &HashSet<&str>) {
        self.approvals.retain(|id, _| awards.contains(id.as_str()));
    }
}

fn hearing_delay(permit: &SavedPermit, now: i64) -> Result<i64, SiteHearingRefusal> {
    if permit.site_hearing_tick.is_some() {
        return Err(SiteHearingRefusal::AlreadyHeard);
    }
    if now < permit.filed_tick || now >= permit.zoning_tick {
        return Err(SiteHearingRefusal::TooLate);
    }
    if permit.variance {
        return Err(SiteHearingRefusal::NotOrdinary);
    }
    match permit.zoning_tick.checked_sub(permit.filed_tick) {
        Some(15) => Ok(HEARING_TICKS - ZONING_TICKS),
        Some(10) => Ok((HEARING_TICKS - ZONING_TICKS) / 2),
        _ => Err(SiteHearingRefusal::NotOrdinary),
    }
}

fn valid_site_hearing(permit: &SavedPermit) -> bool {
    let Some(at) = permit.site_hearing_tick else {
        return true;
    };
    let original = match permit.zoning_tick.checked_sub(permit.filed_tick) {
        Some(65) => permit.zoning_tick.checked_sub(50),
        Some(35) => permit.zoning_tick.checked_sub(25),
        _ => None,
    };
    !permit.variance && at >= permit.filed_tick && original.is_some_and(|end| at < end)
}

fn is_valid(permit: &SavedPermit) -> bool {
    let ticks = [
        permit.filed_tick,
        permit.zoning_tick,
        permit.review_tick,
        permit.permit_tick,
        permit.expires_tick,
    ];
    let names = [permit.lot_id.as_str(), permit.definition_id.as_str()];
    permit.key == names.join("|")
        && ticks.is_sorted()
        && are_counts(ticks)
        && valid_site_hearing(permit)
}

fn request(
    place: &str,
    kind: &Definition,
    tick: i64,
    policy: &Policy,
    procedure: Procedure,
) -> SavedPermit {
    let usual_limit = match kind.zone {
        ZoneKind::Residential if policy.state().density_bonus == 1.0 => Intensity::High,
        ZoneKind::Residential | ZoneKind::Commercial => Intensity::Medium,
        ZoneKind::Industrial => Intensity::High,
    };
    let variance = kind.intensity > usual_limit && !procedure.is_dense;
    let share = 1.0 - policy.state().permitting_cost_reduction.clamp(0.0, 0.5);
    let pace = if procedure.has_deadline { 0.5 } else { 1.0 };
    let zoning = if variance || procedure.has_hearing {
        HEARING_TICKS
    } else {
        ZONING_TICKS
    };
    let zoning_tick = tick + CONCEPT_TICKS + round(zoning as f64 * pace) as i64;
    // Nobody reviews small buildings.
    let review = if kind.intensity == Intensity::Low {
        0
    } else {
        round(REVIEW_TICKS * share * pace) as i64
    };
    let permit_tick = zoning_tick + review + round(PERMIT_TICKS * share * pace) as i64;
    SavedPermit {
        key: key(place, kind),
        lot_id: place.into(),
        definition_id: kind.id.into(),
        zone: kind.zone.into(),
        variance,
        filed_tick: tick,
        site_hearing_tick: None,
        zoning_tick,
        review_tick: zoning_tick + review,
        permit_tick,
        expires_tick: permit_tick + VALID_TICKS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_hearing_preserves_actual_filing_pace_and_is_once_per_permit() {
        let policy = Policy::default();
        let kind = crate::definitions::Definitions::stock()
            .buildings()
            .iter()
            .find(|it| it.zone == ZoneKind::Residential && it.intensity == Intensity::Low)
            .unwrap();
        for (deadline, extension) in [(false, 50), (true, 25)] {
            let mut permits = Permits::default();
            let procedure = Procedure {
                has_deadline: deadline,
                ..Procedure::default()
            };
            assert_eq!(
                permits.stage("lot:1,2", kind, 100, &policy, procedure),
                Stage::Concept
            );
            let original = permits.saved().entitlements[0].clone();
            assert!(
                permits
                    .schedule_site_hearing(&original.key, 99, 102)
                    .is_err()
            );
            assert_eq!(permits.saved().entitlements[0], original);
            assert_eq!(
                permits.schedule_site_hearing(&original.key, 100, 102),
                Ok(extension)
            );
            let changed = permits.saved().entitlements[0].clone();
            assert_eq!(changed.filed_tick, original.filed_tick);
            assert_eq!(changed.zoning_tick, original.zoning_tick + extension);
            assert_eq!(changed.review_tick, original.review_tick + extension);
            assert_eq!(changed.permit_tick, original.permit_tick + extension);
            assert_eq!(changed.expires_tick, original.expires_tick + extension);
            assert!(
                permits
                    .schedule_site_hearing(&original.key, 100, 103)
                    .is_err()
            );
            assert_eq!(permits.saved().entitlements[0], changed);
            let mut invalid = permits.saved();
            invalid.entitlements[0].site_hearing_tick = Some(original.zoning_tick);
            assert!(Permits::load(invalid).is_err());
            let mut restored = Permits::load(permits.saved()).unwrap();
            assert_eq!(restored, permits);
            assert_ne!(
                restored.stage("lot:1,2", kind, original.permit_tick, &policy, procedure),
                Stage::Financing
            );
            assert_eq!(
                restored.stage("lot:1,2", kind, changed.permit_tick, &policy, procedure),
                Stage::Financing
            );
        }
        for (has_hearing, when) in [(true, 102), (false, 115)] {
            let mut permits = Permits::default();
            permits.stage(
                "lot:1,2",
                kind,
                100,
                &policy,
                Procedure {
                    has_hearing,
                    ..Procedure::default()
                },
            );
            let before = permits.saved().entitlements[0].clone();
            assert!(
                permits
                    .schedule_site_hearing(&before.key, 100, when)
                    .is_err()
            );
            assert_eq!(permits.saved().entitlements[0], before);
        }
    }

    #[test]
    fn projects_with_a_hearing_wait_a_month_longer_and_ask_once() {
        let policy = Policy::default();
        let kind = crate::definitions::Definitions::stock()
            .buildings()
            .iter()
            .find(|it| it.zone == ZoneKind::Residential && it.intensity == Intensity::Low)
            .unwrap();
        let wait = |has_hearing, has_deadline| {
            let procedure = Procedure {
                has_hearing,
                has_deadline,
                is_dense: false,
            };
            let mut permits = Permits::default();
            let mut ask = |tick| permits.stage("here", kind, tick, &policy, procedure);
            let ready = (0..500).find(|&tick| ask(tick) == Stage::Financing);
            assert_eq!(permits.filed(), 1);
            ready.unwrap()
        };
        assert_eq!(wait(true, false) - wait(false, false), 50);
        assert_eq!((wait(false, false), wait(false, true)), (25, 15));
        assert_eq!((wait(true, false), wait(true, true)), (75, 40));
    }
}
