//! Patients of clinics and hospitals, who wait for a bed and then stay in it.

use prism_domain::compat::city_save::{SavedPatients, SavedStay, SavedWaiting};
use prism_domain::js_math::{MAX_SAFE_INTEGER, round};
use prism_world::js_math::clamp01;

use crate::services::{Department, InvalidServices, Services, moved_up};
use crate::upkeep::round3;

/// Each time.
const WALK_INS_PER_RESIDENT: f64 = 0.003;
const TICKS_PER_MONTH: u64 = 50;
/// The ticks of a month in which they come. Few other things happen then, and how many come
/// takes a while to find out.
const WALK_INS_AT: [u64; 2] = [22, 46];
const WALK_IN_STAY_TICKS: u64 = 50;
const SHORTEST_AMBULANCE_STAY: f64 = 100.0;
const STAY_FOR_SEVERITY: f64 = 200.0;
/// Then they give up.
const LONGEST_WAIT_TICKS: f64 = 240.0;
/// Waiting this long on average does the most harm.
const HARMFUL_WAIT_TICKS: f64 = 120.0;
/// How much each admission changes the average wait.
const WAIT_SMOOTHING: f64 = 0.1;

/// Patients in beds until a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stay {
    facility: usize,
    patients: u64,
    release_tick: u64,
}

/// Patients who arrived together and wait for a bed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Waiting {
    facility: usize,
    patients: u64,
    arrived_tick: u64,
    stay_ticks: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Patients {
    stays: Vec<Stay>,
    /// Those who arrive at the same tick are served in this order.
    waiting: Vec<Waiting>,
    /// Both count since the city began.
    admitted: u64,
    turned_away: u64,
    /// Average over the last admissions, in ticks.
    recent_wait: f64,
}

/// At one facility, with capacity held fixed and no new arrivals before the next intake.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IntakeReview {
    pub occupied: u64,
    pub waiting: u64,
    pub free_now: u64,
    /// First intake tick that can release existing stays, and how many finish together.
    pub next_discharge: Option<(u64, u64)>,
    pub oldest_deadline: Option<u64>,
    pub admissions: u64,
    pub expirations: u64,
    pub still_waiting: u64,
}

impl Patients {
    /// Summarizes existing cohorts without copying, ordering or advancing the queue.
    pub fn intake_review(&self, facility: usize, tick: u64, staffed: u64) -> IntakeReview {
        let next = tick.saturating_add(1);
        let mut report = IntakeReview::default();
        let mut continuing: u64 = 0;
        for stay in self.stays.iter().filter(|s| s.facility == facility) {
            report.occupied = report.occupied.saturating_add(stay.patients);
            if stay.release_tick > next {
                continuing = continuing.saturating_add(stay.patients);
            }
            let release = stay.release_tick.max(next);
            match &mut report.next_discharge {
                Some((first, count)) if *first == release => {
                    *count = count.saturating_add(stay.patients);
                }
                Some((first, _)) if *first < release => {}
                x => *x = Some((release, stay.patients)),
            }
        }
        let mut due: u64 = 0;
        for group in self.waiting.iter().filter(|g| g.facility == facility) {
            let deadline = group.arrived_tick.saturating_add(LONGEST_WAIT_TICKS as u64);
            report.oldest_deadline =
                Some(report.oldest_deadline.map_or(deadline, |d| d.min(deadline)));
            report.waiting = report.waiting.saturating_add(group.patients);
            if deadline <= next {
                due = due.saturating_add(group.patients);
            }
        }
        // Every cohort at the deadline precedes every younger cohort under the
        // admission rule. Releasing beds first matters when staffing has fallen.
        report.free_now = staffed.saturating_sub(report.occupied);
        report.admissions = staffed.saturating_sub(continuing).min(report.waiting);
        report.expirations = due.saturating_sub(report.admissions);
        report.still_waiting = report.waiting - report.admissions - report.expirations;
        report
    }

    /// `position` finds clinics and hospitals by name.
    pub(crate) fn load(
        saved: SavedPatients,
        position: impl Fn(&str) -> Result<usize, InvalidServices>,
    ) -> Result<Self, InvalidServices> {
        let stays = saved.stays.iter().map(|stay| {
            Ok(Stay {
                facility: position(&stay.facility_id)?,
                patients: some_patients(stay.patients)?,
                release_tick: safe(stay.release_tick)?,
            })
        });
        let waiting = saved.waiting.iter().map(|group| {
            Ok(Waiting {
                facility: position(&group.facility_id)?,
                patients: some_patients(group.patients)?,
                arrived_tick: safe(group.arrived_tick)?,
                stay_ticks: safe(group.stay_ticks)?,
            })
        });
        if !(0.0..=LONGEST_WAIT_TICKS).contains(&saved.recent_wait_ticks) {
            return Err(InvalidServices);
        }
        Ok(Self {
            stays: stays.collect::<Result<_, _>>()?,
            waiting: waiting.collect::<Result<_, _>>()?,
            admitted: safe(saved.admitted)?,
            turned_away: safe(saved.turned_away)?,
            recent_wait: saved.recent_wait_ticks,
        })
    }

    pub(crate) fn saved(&self, id: impl Fn(usize) -> String) -> SavedPatients {
        let stay = |stay: &Stay| SavedStay {
            facility_id: id(stay.facility),
            patients: stay.patients,
            release_tick: stay.release_tick,
        };
        let group = |group: &Waiting| SavedWaiting {
            facility_id: id(group.facility),
            patients: group.patients,
            arrived_tick: group.arrived_tick,
            stay_ticks: group.stay_ticks,
        };
        SavedPatients {
            stays: self.stays.iter().map(stay).collect(),
            waiting: self.waiting.iter().map(group).collect(),
            admitted: self.admitted,
            turned_away: self.turned_away,
            recent_wait_ticks: self.recent_wait,
        }
    }

    pub(crate) fn forget_facility(&mut self, gone: usize) {
        self.stays.retain(|stay| stay.facility != gone);
        self.waiting.retain(|group| group.facility != gone);
        for stay in &mut self.stays {
            stay.facility = moved_up(stay.facility, gone);
        }
        for group in &mut self.waiting {
            group.facility = moved_up(group.facility, gone);
        }
    }

    /// Patients anywhere who wait for a bed.
    pub fn waiting(&self) -> u64 {
        self.waiting.iter().map(|group| group.patients).sum()
    }

    /// The average over the last admissions, in ticks.
    pub fn recent_wait(&self) -> f64 {
        self.recent_wait
    }

    /// Patients who have a bed at a facility, and who wait for one.
    pub fn at(&self, facility: usize) -> (u64, u64) {
        let stays = self.stays.iter().filter(|stay| stay.facility == facility);
        let waiting = self.waiting.iter().filter(|g| g.facility == facility);
        (
            stays.map(|stay| stay.patients).sum(),
            waiting.map(|group| group.patients).sum(),
        )
    }

    fn record_wait(&mut self, ticks: f64) {
        self.recent_wait = round3(self.recent_wait + (ticks - self.recent_wait) * WAIT_SMOOTHING);
    }
}

fn safe(count: u64) -> Result<u64, InvalidServices> {
    if count > MAX_SAFE_INTEGER as u64 {
        return Err(InvalidServices);
    }
    Ok(count)
}

fn some_patients(count: u64) -> Result<u64, InvalidServices> {
    if count == 0 {
        return Err(InvalidServices);
    }
    safe(count)
}

impl Services {
    /// An ambulance brings a patient, whose severity is from 0 to 1. Returns
    /// whether the facility takes patients.
    pub fn admit_from_ambulance(&mut self, facility: usize, tick: u64, severity: f64) -> bool {
        if self.list[facility].definition.department != Department::Healthcare {
            return false;
        }
        let stay = SHORTEST_AMBULANCE_STAY + STAY_FOR_SEVERITY * severity.clamp(0.0, 1.0);
        self.patients.waiting.push(Waiting {
            facility,
            patients: 1,
            arrived_tick: tick,
            stay_ticks: round(stay) as u64,
        });
        true
    }

    /// Some residents walk in at every shift. Larger facilities get more of them.
    /// Whether patients come by themselves in this tick.
    pub(crate) fn brings_walk_ins(tick: u64) -> bool {
        WALK_INS_AT.contains(&(tick % TICKS_PER_MONTH))
    }

    pub(crate) fn receive_walk_ins(&mut self, tick: u64, residents: u64) {
        let total = (residents as f64 * WALK_INS_PER_RESIDENT).floor();
        let facilities = self.of(Department::Healthcare);
        if total <= 0.0 || facilities.is_empty() {
            return;
        }
        let capacity = |at: usize| self.list[at].definition.capacity;
        let together: f64 = facilities.iter().map(|&at| capacity(at)).sum();
        let exact: Vec<_> = facilities
            .iter()
            .map(|&at| total * capacity(at) / together)
            .collect();
        let mut shares: Vec<_> = exact.iter().map(|share| share.floor() as u64).collect();
        let left = total as u64 - shares.iter().sum::<u64>();
        let mut order: Vec<_> = (0..exact.len()).collect();
        order.sort_by(|&a, &b| exact[b].fract().total_cmp(&exact[a].fract()));
        for &at in order.iter().take(left as usize) {
            shares[at] += 1;
        }
        let groups = facilities.iter().zip(shares);
        self.patients
            .waiting
            .extend(
                groups
                    .filter(|&(_, share)| share > 0)
                    .map(|(&facility, patients)| Waiting {
                        facility,
                        patients,
                        arrived_tick: tick,
                        stay_ticks: WALK_IN_STAY_TICKS,
                    }),
            );
    }

    /// Sends home those whose stay is over, and gives free beds to the ones who
    /// have waited longest. Beds need staff.
    pub fn advance_patients(&mut self, tick: u64) {
        self.patients.stays.retain(|stay| stay.release_tick > tick);
        let mut waiting = std::mem::take(&mut self.patients.waiting);
        waiting.sort_by_key(|group| group.arrived_tick);
        let mut free: Vec<_> = (0..self.list.len())
            .map(|at| self.beds(at).saturating_sub(self.patients.at(at).0))
            .collect();
        let patients = &mut self.patients;
        for mut group in waiting {
            // A save can have arrivals in the future.
            let waited = tick as f64 - group.arrived_tick as f64;
            let admitted = group.patients.min(free[group.facility]);
            if admitted > 0 {
                patients.stays.push(Stay {
                    facility: group.facility,
                    patients: admitted,
                    release_tick: tick + group.stay_ticks,
                });
                free[group.facility] -= admitted;
                group.patients -= admitted;
                patients.admitted += admitted;
                patients.record_wait(waited);
            }
            if group.patients == 0 {
                continue;
            }
            if waited >= LONGEST_WAIT_TICKS {
                patients.turned_away += group.patients;
                patients.record_wait(LONGEST_WAIT_TICKS);
            } else {
                patients.waiting.push(group);
            }
        }
    }

    /// How much waiting has spoiled what happens to patients.
    pub(crate) fn outcome_factor(&self) -> f64 {
        round3(1.0 - 0.5 * clamp01(self.patients.recent_wait / HARMFUL_WAIT_TICKS))
    }

    /// Beds with staff, free or not. Zero where no patients are treated.
    pub fn beds(&self, facility: usize) -> u64 {
        let service = &self.list[facility];
        if service.definition.department != Department::Healthcare {
            return 0;
        }
        (service.operation().effective_capacity + 1e-9).floor() as u64
    }

    pub fn patients(&self) -> &Patients {
        &self.patients
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::ServiceKind;
    use prism_domain::compat::city_save::{ByDepartment, SavedServices};
    use prism_world::drainage::Grid;

    pub(super) fn clinic() -> Services {
        let grid = Grid {
            width: 1,
            height: 1,
        };
        let nothing = SavedServices {
            facilities: Vec::new(),
            funding: ByDepartment {
                fire: None,
                police: None,
                healthcare: None,
                education: None,
                garbage: None,
            },
            fiscal_payment_ratio: None,
            next_id: 1,
            upkeep: None,
            resident_staff: None,
        };
        let mut services = Services::load(nothing, &grid).unwrap();
        services.add(ServiceKind::Clinic.definition(), 0);
        services
    }

    #[test]
    fn three_of_a_thousand_residents_walk_in() {
        let mut services = clinic();
        services.receive_walk_ins(0, 999);
        assert_eq!(services.patients().waiting(), 2);
        services.receive_walk_ins(0, 1000);
        assert_eq!(services.patients().waiting(), 5);
    }

    #[test]
    fn hlt01_specialist_referrals_use_staffed_hospital_beds_without_new_demand() {
        let mut services = clinic();
        services.add(ServiceKind::Hospital.definition(), 0);
        assert!(services.beds(1) >= 25);
        services.receive_walk_ins(22, 10_000);
        assert_eq!(services.patients().waiting(), 30);
        services.advance_patients(22);
        assert_eq!(services.patients().at(0), (5, 0));
        assert_eq!(services.patients().at(1), (25, 0));
    }

    #[test]
    fn patients_give_up_after_240_ticks_without_a_bed() {
        let mut services = clinic();
        let beds = services.beds(0);
        for _ in 0..=beds {
            assert!(services.admit_from_ambulance(0, 0, 1.0));
        }
        services.advance_patients(0);
        assert_eq!(services.patients().at(0), (beds, 1));
        services.advance_patients(239);
        assert_eq!(services.patients().at(0), (beds, 1));
        services.advance_patients(240);
        assert_eq!(services.patients().at(0), (beds, 0));
        assert_eq!(services.patients().turned_away, 1);
        // The worst patients stay for 300 ticks.
        services.advance_patients(299);
        assert_eq!(services.patients().at(0).0, beds);
        services.advance_patients(300);
        assert_eq!(services.patients().at(0).0, 0);
    }
}

#[cfg(test)]
mod board_tests {
    use super::*;

    fn stays(facility: usize, patients: u64, release_tick: u64) -> Stay {
        Stay {
            facility,
            patients,
            release_tick,
        }
    }

    fn waits(facility: usize, patients: u64, arrived_tick: u64) -> Waiting {
        Waiting {
            facility,
            patients,
            arrived_tick,
            stay_ticks: 50,
        }
    }

    #[test]
    fn hospital_board_counts_actual_deadlines_and_releases_only_at_this_site() {
        let patients = Patients {
            stays: vec![stays(0, 4, 250), stays(0, 1, 240), stays(1, 18, 239)],
            // Saved order is not required to be oldest first.
            waiting: vec![waits(0, 3, 239), waits(1, 10, 0), waits(0, 2, 0)],
            ..Patients::default()
        };
        let original = patients.clone();
        let report = patients.intake_review(0, 239, 5);
        assert_eq!(
            (report.occupied, report.waiting, report.free_now),
            (5, 5, 0)
        );
        assert_eq!(report.next_discharge, Some((240, 1)));
        assert_eq!(report.oldest_deadline, Some(240));
        assert_eq!(
            (report.admissions, report.expirations, report.still_waiting),
            (1, 1, 3)
        );
        assert_eq!(patients, original);
        let low_staff = patients.intake_review(0, 239, 2);
        assert_eq!((low_staff.admissions, low_staff.expirations), (0, 2));
        let early = patients.intake_review(0, 238, 5);
        assert_eq!(
            (early.admissions, early.expirations, early.still_waiting),
            (0, 0, 5)
        );
    }

    #[test]
    fn hospital_board_after_removal_tracks_reindexed_facility_no_ghost_patients() {
        let mut patients = Patients {
            stays: vec![stays(0, 2, 250), stays(1, 3, 245), stays(1, 2, 245)],
            waiting: vec![waits(0, 7, 10), waits(1, 3, 15)],
            ..Patients::default()
        };
        patients.forget_facility(0);
        let report = patients.intake_review(0, 244, 6);
        assert_eq!(report.next_discharge, Some((245, 5)));
        assert_eq!(report.oldest_deadline, Some(255));
        assert_eq!(
            (report.free_now, report.admissions, report.still_waiting),
            (1, 3, 0)
        );
        let empty = patients.intake_review(1, 244, 0);
        assert_eq!((empty.next_discharge, empty.oldest_deadline), (None, None));
        assert_eq!((empty.occupied, empty.waiting), (0, 0));
    }
    #[test]
    fn patients_come_twice_a_month() {
        let come = (1..=100).filter(|&tick| Services::brings_walk_ins(tick));
        assert_eq!(come.collect::<Vec<_>>(), [22, 46, 72, 96]);
    }

    #[test]
    fn hospital_board_matches_next_real_admission_for_mixed_cohorts() {
        let mut services = super::tests::clinic();
        let beds = services.beds(0);
        assert!(beds > 0);
        for seed in 0..48_u64 {
            let tick = 300 + seed;
            let next = tick + 1;
            let groups = [
                waits(0, 2, tick),
                waits(0, seed % 5 + 1, next - 240),
                waits(0, 3, next - 241),
            ];
            let waits = if seed % 2 == 0 {
                groups.into_iter().rev().collect()
            } else {
                groups.to_vec()
            };
            services.patients = Patients {
                stays: vec![
                    stays(0, (beds + seed % 4).saturating_sub(2), next + 3),
                    stays(0, (seed % 3) + 1, next),
                ],
                waiting: waits,
                ..Patients::default()
            };
            let review = services.patients().intake_review(0, tick, beds);
            let before = services.patients().saved(|_| "clinic".to_owned());
            let restored = Patients::load(before, |_| Ok(0)).unwrap();
            assert_eq!(review, restored.intake_review(0, tick, beds));
            services.advance_patients(next);
            let actual = services.patients();
            assert_eq!(
                (review.admissions, review.expirations, review.still_waiting),
                (actual.admitted, actual.turned_away, actual.at(0).1),
                "case {seed}"
            );
        }
    }
}
