//! What happens to people and vehicles when a line gets other stops.

use prism_domain::transit::Direction;

use super::passengers::{Cohort, Leg};
use crate::economy::names::{LineNumber, StopNumber};

/// A line whose stops have changed. There are always some left.
#[derive(Clone, Copy, Debug)]
pub(super) struct StopChange<'a> {
    pub line: LineNumber,
    pub before: &'a [StopNumber],
    pub after: &'a [StopNumber],
}

impl StopChange<'_> {
    /// The position that a stop had, if it has none now.
    fn lost(&self, line: LineNumber, stop: StopNumber) -> Option<usize> {
        if line != self.line || self.after.contains(&stop) {
            return None;
        }
        self.before.iter().position(|&other| other == stop)
    }

    fn reorient(&self, leg: &mut Leg) {
        if leg.line != self.line || leg.boarding == leg.alighting {
            return;
        }
        let position = |stop| self.after.iter().position(|&other| other == stop);
        if let (Some(board), Some(alight)) = (position(leg.boarding), position(leg.alighting)) {
            leg.direction = if board < alight {
                Direction::Forward
            } else {
                Direction::Reverse
            };
        }
    }

    /// Where to go instead of a stop: to the next stop that is still there,
    /// or to the end of the line.
    pub fn exit(&self, line: LineNumber, stop: StopNumber, direction: Direction) -> StopNumber {
        match self.lost(line, stop) {
            Some(at) => self.next_left(at, direction),
            None => stop,
        }
    }

    /// The next stop that is still there, or the end of the line.
    fn next_left(&self, at: usize, direction: Direction) -> StopNumber {
        let is_left = |stop: &&StopNumber| self.after.contains(stop);
        let next = match direction {
            Direction::Forward => self.before[at + 1..].iter().find(is_left),
            Direction::Reverse => self.before[..at].iter().rfind(is_left),
        };
        let end = match direction {
            Direction::Forward => self.after.last(),
            Direction::Reverse => self.after.first(),
        };
        *next.or(end).expect("a line keeps some stops")
    }

    /// The stop closest to where another one was. New stops count as halfway after
    /// the one before them.
    fn closest(&self, at: usize, direction: Direction) -> StopNumber {
        let position = |stop| self.before.iter().position(|other| other == stop);
        let first = self.after.iter().find_map(position);
        let mut previous = None;
        let mut best: Option<(StopNumber, f64, bool)> = None;
        for stop in self.after {
            let place = if let Some(place) = position(stop) {
                previous = Some(place);
                place as f64
            } else if let Some(previous) = previous {
                previous as f64 + 0.5
            } else {
                first.map_or(at as f64, |first| first as f64 - 0.5)
            };
            let distance = (place - at as f64).abs();
            let is_ahead = (place > at as f64) == (direction == Direction::Forward);
            let is_better = best.is_none_or(|(_, shortest, was_ahead)| {
                distance < shortest || distance == shortest && is_ahead && !was_ahead
            });
            if is_better {
                best = Some((*stop, distance, is_ahead));
            }
        }
        best.expect("a line keeps some stops").0
    }

    /// Changes the rides after this one, and drops those that no longer make sense.
    /// `start` is where people get off now, if that has changed.
    fn replan_transfers(&self, transfers: &mut Vec<Leg>, start: Option<StopNumber>) {
        for at in 0..transfers.len() {
            let leg = &mut transfers[at];
            let boarding = self.lost(leg.line, leg.boarding);
            let alighting = self.lost(leg.line, leg.alighting);
            if boarding.is_none() && alighting.is_none() {
                self.reorient(leg);
                continue;
            }
            if let Some(lost) = boarding {
                let start = start.filter(|stop| at == 0 && self.after.contains(stop));
                leg.boarding = start.unwrap_or_else(|| self.closest(lost, leg.direction));
            }
            if let Some(lost) = alighting {
                leg.alighting = self.closest(lost, leg.direction);
            }
            if leg.boarding == leg.alighting {
                transfers.truncate(at);
                return;
            }
            self.reorient(leg);
        }
    }

    /// For people on board of a vehicle that goes in some direction.
    pub fn replan_ride(&self, cohort: &mut Cohort, direction: Direction) {
        let leg = &mut cohort.leg;
        let exit = self.exit(leg.line, leg.alighting, direction);
        if let Some(lost) = self.lost(leg.line, leg.boarding) {
            leg.boarding = self.after[lost.min(self.after.len() - 1)];
        }
        let start = (exit != leg.alighting).then_some(exit);
        leg.alighting = exit;
        self.replan_transfers(&mut cohort.transfers, start);
    }

    /// For people who wait. Returns whether they still do.
    pub fn replan_wait(&self, cohort: &mut Cohort) -> bool {
        let leg = &mut cohort.leg;
        if self.lost(leg.line, leg.boarding).is_some() {
            return false;
        }
        let exit = self.lost(leg.line, leg.alighting);
        let exit = exit.map(|lost| self.closest(lost, leg.direction));
        if exit == Some(leg.boarding) {
            return false;
        }
        if let Some(exit) = exit {
            leg.alighting = exit;
        }
        self.reorient(leg);
        self.replan_transfers(&mut cohort.transfers, exit);
        true
    }
}
