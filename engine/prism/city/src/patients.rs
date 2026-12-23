//! Patients of clinics and hospitals, who wait for a bed and then stay in it.

use prism_domain::compat::city_save::{SavedPatients, SavedStay, SavedWaiting};
use prism_domain::js_math::{MAX_SAFE_INTEGER, round};
use prism_world::js_math::clamp01;

use crate::services::{Department, InvalidServices, Services, moved_up};
use crate::upkeep::round3;

const WALK_INS_PER_RESIDENT: f64 = 0.003;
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

impl Patients {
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

    fn clinic() -> Services {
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
