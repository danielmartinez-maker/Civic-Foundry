//! How long streets took when the game last looked. Only saves and players see it.

use prism_domain::compat::city_save::{SavedRouting, SavedStreetTimes};

use crate::network::Network;

/// How long a carriageway takes, in ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StreetTime {
    /// The cells it goes from and to.
    pub ends: [usize; 2],
    pub free: f64,
    /// More because of traffic.
    pub congestion: f64,
    /// More because of what is in the way.
    pub obstructions: f64,
    pub is_blocked: bool,
}

#[derive(Clone, Debug)]
pub struct Routing {
    /// Rises whenever something changes.
    epoch: u64,
    times: Times,
}

#[derive(Clone, Debug)]
enum Times {
    /// From a save, until the first look.
    Saved(SavedStreetTimes),
    /// Always in the same order for the same streets.
    Seen(Vec<StreetTime>),
}

impl Times {
    fn saved(&self, network: &Network) -> SavedStreetTimes {
        let times = match self {
            Self::Saved(times) => return times.clone(),
            Self::Seen(times) => times,
        };
        let mut saved = SavedStreetTimes::default();
        for time in times {
            let name = network.name_between(time.ends);
            if time.is_blocked {
                saved.blocked_carriageway_ids.push(name.clone());
            }
            let free = &mut saved.travel_time_ticks_by_carriageway;
            free.insert(name.clone(), time.free);
            let congestion = &mut saved.congestion_penalty_ticks_by_carriageway;
            congestion.insert(name.clone(), time.congestion);
            let obstructions = &mut saved.incident_penalty_ticks_by_carriageway;
            obstructions.insert(name, time.obstructions);
        }
        saved.blocked_carriageway_ids.sort();
        saved
    }
}

impl Routing {
    pub fn load(saved: SavedRouting) -> Self {
        Self {
            epoch: saved.cost_epoch,
            times: Times::Saved(saved.state),
        }
    }

    pub fn saved(&self, network: &Network) -> SavedRouting {
        SavedRouting {
            cost_epoch: self.epoch,
            state: self.times.saved(network),
        }
    }

    /// Notes how long all streets take now.
    pub fn look(&mut self, network: &Network, seen: impl ExactSizeIterator<Item = StreetTime>) {
        let is_same = match &mut self.times {
            // Every tick looks at all streets, so this takes no new memory.
            Times::Seen(times) if times.len() == seen.len() => {
                let mut is_same = true;
                for (time, now) in times.iter_mut().zip(seen) {
                    is_same &= *time == now;
                    *time = now;
                }
                is_same
            }
            times => {
                let now = Times::Seen(seen.collect());
                let is_same = times.saved(network) == now.saved(network);
                *times = now;
                is_same
            }
        };
        self.epoch += u64::from(!is_same);
    }
}
