//! Fires, crimes and patients.

use crate::Invalid;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use prism_domain::cadastre::id_order::id_key;
use prism_domain::compat::city_save::{
    SavedCallStatus, SavedEmergency, SavedEmergencyStatus, SavedEnding,
};
use prism_world::drainage::Grid;
use prism_world::random::SeededRandom;

use crate::calls::{Call, CallKind, Calls, CrashSite};
use crate::economy::names::Place;
use crate::field_services::Places;
use crate::records::{Record, Records};
use crate::service_demand::{FireRisk, Needs, Site, Unresolved};

const RECENT_ENDINGS: usize = 128;
const FIRE_IS_OUT: f64 = 0.01;
const FIRE_SPREADS: f64 = 0.75;

pub use prism_domain::compat::city_save::SavedEmergencyKind as EmergencyKind;

fn call_kind(kind: EmergencyKind) -> CallKind {
    match kind {
        EmergencyKind::Fire => CallKind::Fire,
        EmergencyKind::Police => CallKind::Police,
        EmergencyKind::Medical => CallKind::Medical,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Emergency {
    pub name: String,
    pub kind: EmergencyKind,
    /// The cell of the building.
    pub building: usize,
    pub created: u64,
    /// From 0 to 1.
    pub severity: f64,
    /// Of a fire, how much burns at the moment.
    pub intensity: f64,
    /// Nothing is left of a building from 1 on.
    pub damage: f64,
    pub is_over: bool,
    /// The name of the call for it.
    pub call: String,
    pub has_spread: bool,
    pub crash: Option<CrashSite>,
}

impl Record for Emergency {
    const PREFIX: &'static str = "incident:";

    fn name(&self) -> &str {
        &self.name
    }

    fn is_open(&self) -> bool {
        !self.is_over
    }
}

impl Emergency {
    fn burn(&mut self, is_fought: bool) {
        self.intensity = if is_fought {
            f64::max(0.0, self.intensity - 0.05 * (0.5 + self.severity))
        } else {
            f64::min(1.5, self.intensity + 0.015 * (0.5 + self.severity))
        };
        self.damage = f64::min(1.5, self.damage + self.intensity * 0.0015);
    }
}

/// What decides how emergencies go on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Course<'a, Used> {
    /// Whether the building at a cell is in use.
    pub(crate) used: Used,
    /// The calls for fires that crews of other towns fight.
    pub(crate) aided: &'a BTreeSet<String>,
}

/// The calls for fires that ended in a tick before the city's own vehicles were done.
#[derive(Debug, Default)]
pub(crate) struct EndedFires {
    /// Nothing was left to save.
    pub(crate) lost: Vec<String>,
    /// Others put them out.
    pub(crate) put_out: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Emergencies {
    records: Records<Emergency>,
    /// How the last ones ended, oldest first.
    endings: VecDeque<SavedEnding>,
    /// Crimes to which the police came in time in this tick.
    solved: u32,
    random: SeededRandom,
}

impl Emergencies {
    pub(crate) fn load(
        saved: Vec<SavedEmergency>,
        next_number: u64,
        endings: Vec<SavedEnding>,
        random: u32,
        places: &Places,
    ) -> Result<Self, Invalid> {
        if endings.len() > RECENT_ENDINGS {
            return Err(Invalid("field services"));
        }
        let emergencies = saved
            .into_iter()
            .map(|emergency| load_emergency(emergency, places))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            records: Records::load(emergencies, next_number)?,
            endings: endings.into(),
            solved: 0,
            random: SeededRandom::new(random),
        })
    }

    pub(crate) fn saved(&self, places: &Places) -> (Vec<SavedEmergency>, u64) {
        let emergencies = self.records.all_by_name().into_iter();
        let emergencies = emergencies.map(|emergency| save_emergency(emergency, places));
        (emergencies.collect(), self.records.next_number())
    }

    pub(crate) fn endings(&self) -> Vec<SavedEnding> {
        self.endings.iter().copied().collect()
    }

    pub(crate) fn random_state(&self) -> u32 {
        self.random.state()
    }

    pub(crate) fn all(&self) -> Vec<&Emergency> {
        self.records.all_by_name()
    }

    /// The cells of the buildings that any of them is or was at.
    pub(crate) fn buildings(&self) -> impl Iterator<Item = usize> {
        self.all().into_iter().map(|emergency| emergency.building)
    }

    /// The one with a name.
    pub fn get(&self, name: &str) -> Option<&Emergency> {
        self.records.get(name)
    }

    /// Starts an emergency at a building, calls for help and returns its name.
    pub(crate) fn start(
        &mut self,
        kind: EmergencyKind,
        building: usize,
        severity: f64,
        crash: Option<CrashSite>,
        calls: &mut Calls,
        tick: u64,
    ) -> String {
        let severity = severity.clamp(0.0, 1.0);
        let call = calls.add(call_kind(kind), building, tick, severity, crash.clone());
        let emergency = self.records.add(|name| Emergency {
            name,
            kind,
            building,
            created: tick,
            severity,
            intensity: if kind == EmergencyKind::Fire {
                0.35 + severity * 0.25
            } else {
                severity
            },
            damage: 0.0,
            is_over: false,
            call: call.text(),
            has_spread: false,
            crash,
        });
        emergency.text()
    }

    /// Whether something of a kind goes on at a building.
    pub(crate) fn is_at(&self, kind: EmergencyKind, building: usize) -> bool {
        let mut open = self.records.open();
        open.any(|emergency| emergency.kind == kind && emergency.building == building)
    }

    /// Lets new ones happen by chance. `needs` and `risks` belong to the sites.
    pub(crate) fn break_out(
        &mut self,
        sites: &[Site],
        needs: &[Needs],
        risks: &[FireRisk],
        calls: &mut Calls,
        tick: u64,
    ) {
        let open = self.records.open();
        let open: HashSet<_> = open.map(|it| (it.building, it.kind)).collect();
        for ((site, needs), risk) in sites.iter().zip(needs).zip(risks) {
            for (kind, exposure) in [
                (EmergencyKind::Fire, needs.fire),
                (EmergencyKind::Police, needs.police),
                (EmergencyKind::Medical, needs.healthcare),
            ] {
                if exposure <= 0.0 || open.contains(&(site.cell, kind)) {
                    continue;
                }
                let factor = match kind {
                    EmergencyKind::Fire => 0.5 + 1.5 * risk.score,
                    EmergencyKind::Police | EmergencyKind::Medical => 1.0,
                };
                let chance = f64::min(0.4, exposure * 0.02 * factor);
                if self.random.next_f64() < chance {
                    let severity = exposure.clamp(0.15, 1.0);
                    self.start(kind, site.cell, severity, None, calls, tick);
                }
            }
        }
    }

    /// Whether a call is for a fire that is not over.
    pub(crate) fn is_burning(&self, call: &str) -> bool {
        let mut open = self.records.open();
        open.any(|it| it.kind == EmergencyKind::Fire && it.call == call)
    }

    /// Lets everything take its course for a tick.
    pub(crate) fn advance(
        &mut self,
        course: Course<impl Fn(usize) -> bool>,
        calls: &mut Calls,
        grid: &Grid,
        tick: u64,
    ) -> EndedFires {
        let Course { used, aided } = course;
        let mut ended = EndedFires::default();
        // Most only wait for somebody to come, and nothing changes for them.
        let changes = |it: &Emergency| {
            it.kind == EmergencyKind::Fire
                || !used(it.building)
                || calls.get(&it.call).is_none_or(|call| {
                    let is_over = [SavedCallStatus::Failed, SavedCallStatus::Completed];
                    is_over.contains(&call.status)
                })
        };
        let open = self.records.open_if(changes).into_iter();
        let open: Vec<_> = open.map(|open| open.name.clone()).collect();
        // Where it burns. Only found out if a fire spreads.
        let mut on_fire: Option<HashSet<usize>> = None;
        for name in open {
            let Some(emergency) = self.records.get(&name) else {
                continue;
            };
            let (kind, building) = (emergency.kind, emergency.building);
            let call = calls.get(&emergency.call).cloned();
            let answered = call.as_ref().and_then(|call| {
                let arrived = call.response.arrived;
                arrived.or(call.completed)
            });
            let answered = answered.unwrap_or(tick);
            let is_alive = |call: &Call| call.status != SavedCallStatus::Failed && used(building);
            let Some(call) = call.filter(is_alive) else {
                self.end(&name, false, answered);
                on_fire = None;
                continue;
            };
            let is_done = call.status == SavedCallStatus::Completed;
            if kind != EmergencyKind::Fire {
                if is_done {
                    self.end(&name, true, answered);
                }
                continue;
            }

            let is_aided = aided.contains(&call.name);
            let is_fought = is_done
                || is_aided
                || matches!(
                    call.status,
                    SavedCallStatus::Servicing | SavedCallStatus::Returning
                );
            let burning = self.records.change(&name, |fire| {
                fire.burn(is_fought);
                let spreads = fire.intensity >= FIRE_SPREADS && !fire.has_spread;
                fire.has_spread |= spreads;
                (spreads, fire.severity, fire.intensity, fire.damage)
            });
            let Some((spreads, severity, intensity, damage)) = burning else {
                continue;
            };
            if spreads {
                let mut near: Vec<_> = grid.sides(building).collect();
                near.retain(|&cell| used(cell));
                near.sort_unstable_by_key(|&cell| Place::of(cell, grid.width));
                for cell in near {
                    let on_fire = on_fire.get_or_insert_with(|| {
                        let fires = self.records.open();
                        let fires = fires.filter(|it| it.kind == EmergencyKind::Fire);
                        fires.map(|it| it.building).collect()
                    });
                    if on_fire.insert(cell) {
                        let severity = f64::max(0.2, severity * 0.5);
                        self.start(EmergencyKind::Fire, cell, severity, None, calls, tick);
                    }
                }
            }
            if is_fought && intensity <= FIRE_IS_OUT {
                self.end(&name, true, answered);
                on_fire = None;
                if is_aided && !is_done {
                    ended.put_out.push(call.name);
                }
            } else if damage >= 1.0 {
                self.end(&name, false, answered);
                on_fire = None;
                if !is_done {
                    ended.lost.push(call.name);
                }
            }
        }
        ended
    }

    /// Ends an emergency that somebody came for at a tick, if anybody did.
    fn end(&mut self, name: &str, success: bool, tick: u64) {
        let ended = self.records.change(name, |emergency| {
            emergency.is_over = true;
            let is_crime = emergency.kind == EmergencyKind::Police && emergency.crash.is_none();
            (emergency.kind, emergency.created, is_crime)
        });
        if let Some((kind, created, is_crime)) = ended {
            self.solved += u32::from(is_crime && success);
            self.record(SavedEnding {
                kind,
                success,
                response_ticks: tick.saturating_sub(created).max(1),
            });
        }
    }

    /// Hands over how many crimes the police came to in time since it was last asked.
    pub(crate) fn take_solved(&mut self) -> u32 {
        std::mem::take(&mut self.solved)
    }

    /// Ends what a call that was cancelled was for, as if nobody ever came.
    pub(crate) fn fail_call(&mut self, call: &str, tick: u64) {
        let open = self.records.open_by_name().into_iter();
        let failed = open.filter(|emergency| emergency.call == call);
        let names: Vec<_> = failed.map(|emergency| emergency.name.clone()).collect();
        for name in names {
            self.end(&name, false, tick);
        }
    }

    /// Notes one that nobody could be called for.
    pub(crate) fn miss(&mut self, kind: EmergencyKind) {
        self.record(SavedEnding {
            kind,
            success: false,
            response_ticks: 1,
        });
    }

    fn record(&mut self, ending: SavedEnding) {
        self.endings.push_back(ending);
        while self.endings.len() > RECENT_ENDINGS {
            self.endings.pop_front();
        }
    }

    /// Forgets what happened at a building, or was the reason for these calls.
    pub(crate) fn forget_building(&mut self, building: usize, calls: &[String]) {
        self.records.remove_if(|emergency| {
            emergency.building == building || calls.contains(&emergency.call)
        });
    }

    /// How severe the open ones at each building are, added up.
    pub(crate) fn unresolved(&self) -> HashMap<usize, Unresolved> {
        let mut unresolved: HashMap<usize, Unresolved> = HashMap::new();
        for emergency in self.records.open_by_name() {
            let sums = unresolved.entry(emergency.building).or_default();
            let sum = match emergency.kind {
                EmergencyKind::Fire => &mut sums.fire,
                EmergencyKind::Police => &mut sums.police,
                EmergencyKind::Medical => &mut sums.healthcare,
            };
            *sum += emergency.severity;
        }
        unresolved
    }

    /// How well the last ones of a kind ended, from 0 to 1.
    pub(crate) fn outcome(&self, kind: EmergencyKind) -> f64 {
        let endings = self.endings.iter().filter(|ending| ending.kind == kind);
        let (count, sum) = endings.fold((0_u32, 0.0), |(count, sum), ending| {
            let score = if ending.success {
                f64::max(0.5, 1.0 - ending.response_ticks as f64 / 300.0)
            } else {
                0.0
            };
            (count + 1, sum + score)
        });
        if count == 0 {
            0.5
        } else {
            sum / f64::from(count)
        }
    }

    /// The calls of fires that ended because nothing was left. Old saves can have
    /// such calls that are still open.
    pub(crate) fn lost_calls(&self) -> Vec<String> {
        let all = self.records.all_by_name().into_iter();
        let mut calls: Vec<_> = all
            .filter(|fire| {
                fire.is_over
                    && fire.kind == EmergencyKind::Fire
                    && fire.damage >= 1.0
                    && fire.intensity > FIRE_IS_OUT
            })
            .map(|fire| fire.call.clone())
            .collect();
        calls.sort_by_cached_key(|call| id_key(call));
        calls
    }

    /// Whether every emergency fits its call, and every call for a crash has one.
    pub(crate) fn fit(&self, calls: &[&Call]) -> bool {
        let calls_by_name: HashMap<_, _> = calls.iter().map(|call| (&call.name, *call)).collect();
        let mut answered = HashSet::new();
        let fits = |emergency: &&Emergency| {
            let call = calls_by_name.get(&emergency.call);
            answered.insert(emergency.call.clone())
                && call.is_some_and(|call| {
                    let is_same = call.crash == emergency.crash;
                    is_same && (call.crash.is_none() || call.kind == call_kind(emergency.kind))
                })
        };
        let all_fit = self.all().iter().all(fits);
        let mut crashes = calls.iter().filter(|call| call.crash.is_some());
        all_fit && crashes.all(|call| answered.contains(&call.name))
    }
}

fn load_emergency(saved: SavedEmergency, places: &Places) -> Result<Emergency, Invalid> {
    Ok(Emergency {
        name: saved.id,
        kind: saved.kind,
        building: places
            .building(&saved.target_building_id)
            .ok_or(Invalid("field services"))?,
        created: saved.created_tick,
        severity: saved.severity,
        intensity: saved.intensity,
        damage: saved.damage,
        is_over: saved.status == SavedEmergencyStatus::Resolved,
        call: saved.service_job_id,
        has_spread: saved.spread_triggered,
        crash: saved
            .roadway_target
            .map(|site| CrashSite::load(site, places))
            .transpose()?,
    })
}

fn save_emergency(emergency: &Emergency, places: &Places) -> SavedEmergency {
    SavedEmergency {
        id: emergency.name.clone(),
        kind: emergency.kind,
        target_building_id: places.building_name(emergency.building),
        created_tick: emergency.created,
        severity: emergency.severity,
        intensity: emergency.intensity,
        damage: emergency.damage,
        status: if emergency.is_over {
            SavedEmergencyStatus::Resolved
        } else {
            SavedEmergencyStatus::Active
        },
        service_job_id: emergency.call.clone(),
        spread_triggered: emergency.has_spread,
        roadway_target: emergency.crash.as_ref().map(|site| site.saved(places)),
    }
}
