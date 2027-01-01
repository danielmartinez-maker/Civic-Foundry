//! How long streets took when the game last looked. Only saves and players see it.

use std::sync::Arc;

use prism_domain::compat::city_save::{SavedRouting, SavedStreetTimes};

use crate::network::Network;
use crate::obstructions::Effect;

/// How much longer a carriageway takes than when it is empty, in ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StreetTime {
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

/// By carriageway of a network. Streets may have changed since then.
#[derive(Clone, Debug)]
struct Seen {
    times: Vec<StreetTime>,
    /// What they followed from.
    ticks: Vec<f64>,
    effects: Vec<Effect>,
}

#[derive(Clone, Debug)]
enum Times {
    /// From a save, until the first look.
    Saved(SavedStreetTimes),
    Seen(Arc<Network>, Seen),
}

impl Times {
    fn saved(&self) -> SavedStreetTimes {
        let (network, times) = match self {
            Self::Saved(times) => return times.clone(),
            Self::Seen(network, seen) => (network, &seen.times),
        };
        let mut saved = SavedStreetTimes::default();
        for (way, time) in times.iter().enumerate() {
            let name = network.name_between(network.ends_of(way));
            if time.is_blocked {
                saved.blocked_carriageway_ids.push(name.clone());
            }
            let free = &mut saved.travel_time_ticks_by_carriageway;
            free.insert(name.clone(), network.road_kind(way).free_flow_ticks());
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

    pub fn saved(&self) -> SavedRouting {
        SavedRouting {
            cost_epoch: self.epoch,
            state: self.times.saved(),
        }
    }

    /// Notes how long all streets take now: the ticks for each, and what is in the way there.
    pub fn look(&mut self, network: &Arc<Network>, ticks: &[f64], effects: &[Effect]) {
        let time = |way: usize| StreetTime {
            congestion: f64::max(0.0, ticks[way] - network.road_kind(way).free_flow_ticks()),
            obstructions: effects[way].delay,
            is_blocked: effects[way].is_closed() || effects[way].has_no_lanes,
        };
        let is_same = match &mut self.times {
            // Every tick looks at all streets, and for most nothing has changed.
            Times::Seen(before, seen) if Arc::ptr_eq(before, network) => {
                let mut is_same = true;
                for (way, (&ticks, effect)) in ticks.iter().zip(effects).enumerate() {
                    if seen.ticks[way] == ticks && seen.effects[way] == *effect {
                        continue;
                    }
                    (seen.ticks[way], seen.effects[way]) = (ticks, *effect);
                    let now = time(way);
                    is_same &= seen.times[way] == now;
                    seen.times[way] = now;
                }
                is_same
            }
            times @ (Times::Saved(_) | Times::Seen(..)) => {
                let seen = Seen {
                    times: (0..ticks.len()).map(time).collect(),
                    ticks: ticks.to_vec(),
                    effects: effects.to_vec(),
                };
                let now = Times::Seen(network.clone(), seen);
                let is_same = times.saved() == now.saved();
                *times = now;
                is_same
            }
        };
        self.epoch += u64::from(!is_same);
    }
}
