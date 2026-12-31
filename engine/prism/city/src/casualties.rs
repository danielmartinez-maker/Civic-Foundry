//! People whom disasters hurt, and fires that earthquakes start. Each is an emergency like
//! any other; this knows which ones belong to the last disaster.

pub use prism_domain::casualties::Disaster;
use prism_domain::casualties::SavedCasualties;

use crate::weather::hash_unit;

/// An emergency belongs to the disaster before it for so long.
const LASTS: u64 = 100;
/// Fewer people than this in a building are hurt less often.
const CROWD: f64 = 10.0;
/// The chance that somebody is hurt in a crowded building, for each point that its
/// structure loses in an earthquake.
const PER_POINT: f64 = 0.04;
/// The same for a fire.
const FIRE_PER_POINT: f64 = 0.01;
const MOST_CHANCE: f64 = 0.6;
/// The chance that the worst storm hurts somebody in a crowded building in a round.
const STORM_CHANCE: f64 = 0.02;
/// The same for deep water.
const FLOOD_CHANCE: f64 = 0.05;

/// How much more likely somebody is hurt where many people are.
fn crowding(people: f64) -> f64 {
    f64::min(1.0, people / CROWD)
}

/// The chance that an earthquake hurts somebody in a building whose structure loses so
/// many points.
pub(crate) fn quake_chance(lost: f64, people: f64) -> f64 {
    f64::min(MOST_CHANCE, PER_POINT * lost) * crowding(people)
}

/// The chance that an earthquake sets it on fire.
pub(crate) fn fire_chance(lost: f64) -> f64 {
    f64::min(MOST_CHANCE, FIRE_PER_POINT * lost)
}

/// The chance that a storm hurts somebody there in a round.
pub(crate) fn storm_chance(strength: f64, people: f64) -> f64 {
    STORM_CHANCE * strength * crowding(people)
}

/// The same for deep water.
pub(crate) fn flood_chance(people: f64) -> f64 {
    FLOOD_CHANCE * crowding(people)
}

/// Whether something with this chance happens in a building.
pub(crate) fn strikes(seed: u32, tick: u64, what: &str, cell: usize, chance: f64) -> bool {
    hash_unit(seed, tick, &format!("{what}|{cell}")) < chance
}

/// Saved casualties that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCasualties;

/// The emergencies of the last disaster that caused any.
#[derive(Clone, Debug, PartialEq)]
pub struct Casualties {
    pub cause: Disaster,
    /// When the first was.
    pub since: u64,
    /// The names of emergencies.
    pub hurt: Vec<String>,
    pub fires: Vec<String>,
}

impl Casualties {
    /// `is_medical` and `is_fire` tell whether there is such an emergency.
    pub(crate) fn load(
        saved: SavedCasualties,
        now: u64,
        is_medical: impl Fn(&str) -> bool,
        is_fire: impl Fn(&str) -> bool,
    ) -> Result<Self, InvalidCasualties> {
        let SavedCasualties {
            cause,
            since,
            hurt,
            fires,
        } = saved;
        let is_valid = since <= now
            && hurt.iter().all(|it| is_medical(it))
            && fires.iter().all(|it| is_fire(it));
        let mut names: Vec<_> = hurt.iter().chain(&fires).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        if !is_valid || names.len() != count {
            return Err(InvalidCasualties);
        }
        Ok(Self {
            cause,
            since,
            hurt,
            fires,
        })
    }

    /// Without those that `is_known` does not know, as their buildings are gone.
    pub(crate) fn saved(&self, is_known: impl Fn(&str) -> bool) -> SavedCasualties {
        let known = |names: &[String]| {
            let names = names.iter().filter(|it| is_known(it));
            names.cloned().collect()
        };
        SavedCasualties {
            cause: self.cause,
            since: self.since,
            hurt: known(&self.hurt),
            fires: known(&self.fires),
        }
    }

    /// Whether what a disaster does at a tick belongs to these.
    pub(crate) fn is_same(&self, cause: Disaster, tick: u64) -> bool {
        self.cause == cause && tick < self.since + LASTS
    }

    /// Whether people still talk about it.
    pub fn is_recent(&self, now: u64) -> bool {
        now < self.since + LASTS
    }
}
