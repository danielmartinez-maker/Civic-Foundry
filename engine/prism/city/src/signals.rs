//! Who may go at a junction, from `IntersectionControlSystem` in
//! `IntersectionSystem.ts`.

use prism_domain::compat::city_save::{SavedControl, SavedSignalTiming};
use prism_domain::js_math::MAX_SAFE_INTEGER;

use crate::network::TurnKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// Vehicles go one after the other, whichever way they come.
    Stop,
    Signal,
}

impl From<SavedControl> for Control {
    fn from(saved: SavedControl) -> Self {
        match saved {
            SavedControl::Stop => Self::Stop,
            SavedControl::Signal => Self::Signal,
        }
    }
}

impl From<Control> for SavedControl {
    fn from(control: Control) -> Self {
        match control {
            Control::Stop => Self::Stop,
            Control::Signal => Self::Signal,
        }
    }
}

/// How long each light is green in a cycle, in ticks. They follow each other in
/// this order. Streets that run east and west are horizontal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignalTiming {
    horizontal: u64,
    horizontal_left: u64,
    vertical: u64,
    vertical_left: u64,
    /// When in the game's time the cycle begins.
    offset: u64,
}

/// A green of no length, a cycle that is not the sum of its greens, or an offset
/// beyond it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidTiming;

impl Default for SignalTiming {
    fn default() -> Self {
        Self {
            horizontal: 30,
            horizontal_left: 10,
            vertical: 30,
            vertical_left: 10,
            offset: 0,
        }
    }
}

/// Whether a turn has a green light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Green,
    /// Only if nobody with a green light goes.
    RightOnRed,
    Red,
}

impl SignalTiming {
    fn cycle(&self) -> u64 {
        self.horizontal + self.horizontal_left + self.vertical + self.vertical_left
    }

    /// How long people have to wait for a green light to cross a street. They go
    /// along with the traffic on the other one.
    pub fn wait_to_cross(&self, is_horizontal: bool, at: f64) -> f64 {
        let (start, green) = if is_horizontal {
            (0, self.horizontal)
        } else {
            (self.horizontal + self.horizontal_left, self.vertical)
        };
        let cycle = self.cycle();
        let since = at.floor() as i64 - self.offset as i64 - start as i64;
        let phase = since.rem_euclid(cycle as i64) as u64;
        if phase < green {
            0.0
        } else {
            (cycle - phase) as f64 - (at - at.floor())
        }
    }

    /// When the green begins that a turn needs, since the cycle began, and how long it is.
    fn green(&self, turn: TurnKind, is_horizontal: bool) -> (u64, u64) {
        let half = self.horizontal + self.horizontal_left;
        match (is_horizontal, turn == TurnKind::Left) {
            (true, false) => (0, self.horizontal),
            (true, true) => (self.horizontal, self.horizontal_left),
            (false, false) => (half, self.vertical),
            (false, true) => (half + self.vertical, self.vertical_left),
        }
    }

    /// When someone is through who comes at a time and needs this many ticks of green. Those
    /// who turn right need no green, as they can go whenever there is a gap.
    pub(crate) fn get_through(
        &self,
        turn: TurnKind,
        is_horizontal: bool,
        at: f64,
        work: f64,
    ) -> f64 {
        if turn == TurnKind::Right {
            return at + work;
        }
        let (start, green) = self.green(turn, is_horizontal);
        let [cycle, green] = [self.cycle(), green].map(|ticks| ticks as f64);
        let since = at - self.offset as f64 - start as f64;
        let phase = (since % cycle + cycle) % cycle;
        let mut work = work;
        if phase < green {
            if work <= green - phase {
                return at + work;
            }
            work -= green - phase;
        }
        let next = at + cycle - phase;
        let full = f64::max(0.0, (work / green).ceil() - 1.0);
        next + full * cycle + (work - full * green)
    }

    /// How many times longer a queue takes because it only moves while there is green.
    pub(crate) fn slowdown(&self, turn: TurnKind, is_horizontal: bool) -> f64 {
        if turn == TurnKind::Right {
            return 1.0;
        }
        self.cycle() as f64 / self.green(turn, is_horizontal).1 as f64
    }

    pub fn light(&self, turn: TurnKind, is_horizontal: bool, tick: u64) -> Light {
        let cycle = self.cycle();
        let phase = (tick % cycle + cycle - self.offset) % cycle;
        let half = self.horizontal + self.horizontal_left;
        let (since, green) = match (is_horizontal, phase.checked_sub(half)) {
            (true, None) => (phase, self.horizontal),
            (false, Some(since)) => (since, self.vertical),
            // The other street's half.
            _ if turn == TurnKind::Right => return Light::RightOnRed,
            _ => return Light::Red,
        };
        match (turn, since < green) {
            (TurnKind::Left, false) | (TurnKind::Through | TurnKind::Right, true) => Light::Green,
            (TurnKind::Right, false) => Light::RightOnRed,
            _ => Light::Red,
        }
    }
}

impl TryFrom<SavedSignalTiming> for SignalTiming {
    type Error = InvalidTiming;

    fn try_from(saved: SavedSignalTiming) -> Result<Self, InvalidTiming> {
        let greens = [
            saved.horizontal_through_ticks,
            saved.horizontal_left_ticks,
            saved.vertical_through_ticks,
            saved.vertical_left_ticks,
        ];
        let limit = MAX_SAFE_INTEGER as u64;
        let is_valid = saved.cycle_ticks <= limit
            && greens.iter().all(|green| (1..=limit).contains(green))
            && greens.iter().sum::<u64>() == saved.cycle_ticks
            && saved.phase_offset_ticks < saved.cycle_ticks;
        let [horizontal, horizontal_left, vertical, vertical_left] = greens;
        is_valid
            .then_some(Self {
                horizontal,
                horizontal_left,
                vertical,
                vertical_left,
                offset: saved.phase_offset_ticks,
            })
            .ok_or(InvalidTiming)
    }
}

impl From<SignalTiming> for SavedSignalTiming {
    fn from(timing: SignalTiming) -> Self {
        Self {
            cycle_ticks: timing.cycle(),
            horizontal_through_ticks: timing.horizontal,
            horizontal_left_ticks: timing.horizontal_left,
            vertical_through_ticks: timing.vertical,
            vertical_left_ticks: timing.vertical_left,
            phase_offset_ticks: timing.offset,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_follow_each_other() {
        let timing = SignalTiming::default();
        let green = |tick| {
            let turns = [TurnKind::Through, TurnKind::Left];
            let mut lights = Vec::new();
            for is_horizontal in [true, false] {
                for turn in turns {
                    if timing.light(turn, is_horizontal, tick) == Light::Green {
                        lights.push((is_horizontal, turn));
                    }
                }
            }
            lights
        };
        assert_eq!(green(0), [(true, TurnKind::Through)]);
        assert_eq!(green(30), [(true, TurnKind::Left)]);
        assert_eq!(green(40), [(false, TurnKind::Through)]);
        assert_eq!(green(79), [(false, TurnKind::Left)]);
        assert_eq!(green(80), [(true, TurnKind::Through)]);
    }

    #[test]
    fn an_offset_moves_the_cycle() {
        let timing = SignalTiming {
            offset: 5,
            ..SignalTiming::default()
        };
        assert_eq!(timing.light(TurnKind::Left, false, 4), Light::Green);
        assert_eq!(timing.light(TurnKind::Through, true, 5), Light::Green);
        assert_eq!(timing.light(TurnKind::Right, false, 5), Light::RightOnRed);
    }

    /// Counts the ticks of green one by one.
    #[test]
    fn planners_know_when_lights_turn_green() {
        let timing = SignalTiming {
            offset: 7,
            ..SignalTiming::default()
        };
        for is_horizontal in [true, false] {
            for turn in [TurnKind::Through, TurnKind::Left] {
                for (at, work) in (0..200).flat_map(|at| [1, 5, 60].map(|work| (at, work))) {
                    let green =
                        |&tick: &u64| timing.light(turn, is_horizontal, tick) == Light::Green;
                    let last = (at..).filter(green).nth(work - 1).unwrap();
                    let through = timing.get_through(turn, is_horizontal, at as f64, work as f64);
                    assert_eq!(through, (last + 1) as f64, "{turn:?} {at} {work}");
                }
            }
        }
        assert_eq!(timing.get_through(TurnKind::Right, true, 50.0, 4.0), 54.0);
    }
}
