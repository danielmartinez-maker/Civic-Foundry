//! People who wait for transit.

use prism_domain::transit::Direction;

use crate::economy::names::{LineNumber, StopNumber};

pub(super) const SPLIT: &str = "passenger-split:";
const TOLERANCE: f64 = 1e-9;

/// A ride on one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leg {
    pub line: LineNumber,
    pub direction: Direction,
    pub boarding: StopNumber,
    pub alighting: StopNumber,
}

/// People who travel together.
#[derive(Clone, Debug, PartialEq)]
pub struct Cohort {
    pub name: String,
    pub trip: String,
    pub weight: f64,
    /// The ride they wait for or are on.
    pub leg: Leg,
    /// The rides after it.
    pub transfers: Vec<Leg>,
    /// The road cell where they want to go.
    pub destination: usize,
    pub waiting_since: u64,
    /// What they paid all together for the ride they are on.
    pub paid: Option<f64>,
    /// Previous successful ride's alighting tick. Independent of the current ride's refund.
    pub transfer_since: Option<u64>,
}

impl Cohort {
    /// Gets off to wait for the next line. `None` if they are where they want to be.
    pub(super) fn change(mut self, tick: u64) -> Option<Self> {
        if self.transfers.is_empty() {
            return None;
        }
        self.leg = self.transfers.remove(0);
        self.waiting_since = tick;
        Some(self)
    }

    pub(super) fn order(&self) -> (u64, impl Ord + '_) {
        (self.waiting_since, name_order(&self.name))
    }
}

/// Puts names with the same beginning in the order of the numbers at their end.
pub(super) fn name_order(name: &str) -> impl Ord + '_ {
    let start = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &name[start.len()..];
    let number = digits.trim_start_matches('0');
    (start, !digits.is_empty(), number.len(), number, name)
}

/// Where people wait for a line in one direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Platform {
    pub stop: StopNumber,
    pub line: LineNumber,
    pub direction: Direction,
}

impl Platform {
    pub(super) fn of(leg: &Leg) -> Self {
        Self {
            stop: leg.boarding,
            line: leg.line,
            direction: leg.direction,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Queue {
    pub platform: Platform,
    /// Never empty. Those who came first are first.
    pub cohorts: Vec<Cohort>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Queues {
    pub(super) list: Vec<Queue>,
    /// The number of the next cohort that is split because not all fit.
    pub(super) next_split: u64,
}

impl Queues {
    fn at(&self, platform: Platform) -> Option<usize> {
        let mut platforms = self.list.iter().map(|queue| queue.platform);
        platforms.position(|other| other == platform)
    }

    pub fn list(&self) -> &[Queue] {
        &self.list
    }

    pub(super) fn add(&mut self, mut cohort: Cohort) {
        cohort.paid = None;
        let platform = Platform::of(&cohort.leg);
        let Some(at) = self.at(platform) else {
            let cohorts = vec![cohort];
            self.list.push(Queue { platform, cohorts });
            return;
        };
        let cohorts = &mut self.list[at].cohorts;
        let place = cohorts.partition_point(|other| other.order() <= cohort.order());
        cohorts.insert(place, cohort);
    }

    /// Lets people board as long as there is room, and returns them.
    pub(super) fn board(&mut self, platform: Platform, room: f64) -> Vec<Cohort> {
        let mut boarded = Vec::new();
        let Some(at) = self.at(platform) else {
            return boarded;
        };
        let cohorts = &mut self.list[at].cohorts;
        let mut room = room.max(0.0);
        while room > TOLERANCE
            && let Some(first) = cohorts.first_mut()
        {
            if first.weight <= room + TOLERANCE {
                room -= first.weight;
                boarded.push(cohorts.remove(0));
                continue;
            }
            boarded.push(Cohort {
                name: format!("{SPLIT}{}", self.next_split),
                weight: room,
                ..first.clone()
            });
            self.next_split += 1;
            first.weight -= room;
            break;
        }
        if cohorts.is_empty() {
            self.list.remove(at);
        }
        boarded
    }

    /// Lets those go who came before a tick. `latest` tells it for each line.
    pub(super) fn give_up(&mut self, latest: impl Fn(LineNumber) -> u64) {
        for queue in &mut self.list {
            let latest = latest(queue.platform.line);
            // Those who came first are first.
            let gone = queue
                .cohorts
                .partition_point(|it| it.waiting_since < latest);
            queue.cohorts.drain(..gone);
        }
        self.list.retain(|queue| !queue.cohorts.is_empty());
    }

    /// Who waits for a line at a stop, in both directions.
    pub fn waiting_for(&self, line: LineNumber, stop: StopNumber) -> f64 {
        let mut queues: Vec<_> = self.list.iter().collect();
        queues.retain(|queue| queue.platform.line == line && queue.platform.stop == stop);
        queues.sort_by_cached_key(|queue| queue.platform.name());
        queues
            .iter()
            .fold(0.0, |sum, queue| sum + weight(&queue.cohorts))
    }

    /// Who waits at a stop, by platform in the order of the game's names.
    pub fn at_stop(&self, stop: StopNumber) -> Vec<&[Cohort]> {
        let mut queues: Vec<_> = self.list.iter().collect();
        queues.retain(|queue| queue.platform.stop == stop);
        queues.sort_by_cached_key(|queue| queue.platform.name());
        let queues = queues.into_iter();
        queues.map(|queue| queue.cohorts.as_slice()).collect()
    }

    pub(super) fn waiting(&self, platform: Platform) -> f64 {
        self.at(platform)
            .map_or(0.0, |at| weight(&self.list[at].cohorts))
    }

    /// Changes the plans of everyone who waits, and returns those who give up, in
    /// the order they came. A changed boarding direction changes platforms.
    pub(super) fn replan(&mut self, mut replan: impl FnMut(&mut Cohort) -> bool) -> Vec<Cohort> {
        // The game goes on with the queues in this order.
        self.list.sort_by_cached_key(|queue| queue.platform.name());
        let mut stranded = Vec::new();
        let mut moved = Vec::new();
        for queue in &mut self.list {
            let platform = queue.platform;
            for mut cohort in std::mem::take(&mut queue.cohorts) {
                if !replan(&mut cohort) {
                    stranded.push(cohort);
                } else if Platform::of(&cohort.leg) == platform {
                    queue.cohorts.push(cohort);
                } else {
                    moved.push(cohort);
                }
            }
        }
        self.list.retain(|queue| !queue.cohorts.is_empty());
        for cohort in moved {
            self.add(cohort);
        }
        stranded.sort_by(|a, b| a.order().cmp(&b.order()));
        stranded
    }
}

/// All people, added up in this order.
pub(crate) fn weight(cohorts: &[Cohort]) -> f64 {
    cohorts.iter().fold(0.0, |sum, cohort| sum + cohort.weight)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_count_up() {
        let sorted = ["a", "a1", "a02", "a2", "a10", "a:1", "b", "b:12:c", "b:2:c"];
        assert!(sorted.is_sorted_by_key(|name| name_order(name)));
        let mut reversed = sorted;
        reversed.reverse();
        reversed.sort_by(|a, b| name_order(a).cmp(&name_order(b)));
        assert_eq!(reversed, sorted);
    }
}
