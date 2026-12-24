//! What moves between ticks: vehicles, cranes and the lights of service vehicles. Curves
//! were sampled from the animations that the pictures come from.

use std::f64::consts::PI;

use prism_city::building_types::Intensity;
use prism_domain::compat::city_save::{SavedDuty, SavedResponderKind};
use prism_domain::math::sin;

use super::art::Stage;
use super::camera::Point;

/// Pictures for each second of movement.
const RATE: f64 = 60.0;

/// How a vehicle moves during a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Steady,
    PullingAway,
    Braking,
}

/// Shares of the way, out of 10,000, at equal times.
const PULLING_AWAY: [u16; 61] = [
    0, 9, 29, 58, 95, 140, 191, 249, 313, 383, 459, 541, 628, 721, 818, 922, 1030, 1143, 1261,
    1384, 1511, 1644, 1781, 1922, 2068, 2219, 2373, 2533, 2696, 2864, 3035, 3212, 3392, 3576, 3765,
    3957, 4154, 4354, 4558, 4767, 4979, 5195, 5415, 5638, 5866, 6097, 6332, 6571, 6813, 7059, 7308,
    7562, 7818, 8079, 8343, 8610, 8881, 9156, 9434, 9715, 10000,
];
const BRAKING: [u16; 61] = [
    0, 452, 894, 1323, 1742, 2149, 2546, 2930, 3304, 3666, 4019, 4359, 4690, 5008, 5317, 5614,
    5902, 6178, 6444, 6699, 6945, 7179, 7405, 7619, 7824, 8018, 8203, 8377, 8543, 8698, 8844, 8980,
    9108, 9226, 9335, 9435, 9526, 9608, 9683, 9748, 9806, 9855, 9897, 9931, 9958, 9977, 9991, 9998,
    10000, 10000, 10000, 10000, 10000, 10000, 10000, 10000, 10000, 10000, 10000, 10000, 10000,
];

/// The share of a tick that has passed, in whole pictures.
pub fn passed(ms: f64, tick_ms: f64, is_still: bool) -> f64 {
    if is_still || !tick_ms.is_finite() || tick_ms <= 0.0 || ms >= tick_ms {
        return 1.0;
    }
    if !ms.is_finite() || ms <= 0.0 {
        return 0.0;
    }
    let pictures = (ms * RATE / 1000.0 + 1e-8).floor();
    f64::min(1.0, pictures / (tick_ms * RATE / 1000.0))
}

impl Pace {
    /// Whether a vehicle has to stop, and whether it was already driving.
    pub fn of(is_stopping: bool, was_moving: bool) -> Self {
        match (is_stopping, was_moving) {
            (true, _) => Self::Braking,
            (false, true) => Self::Steady,
            (false, false) => Self::PullingAway,
        }
    }

    /// The share of the way that lies behind after a share of the time.
    pub fn way(self, time: f64) -> f64 {
        let samples = match self {
            Self::Steady => return time,
            Self::PullingAway => &PULLING_AWAY,
            Self::Braking => &BRAKING,
        };
        if time <= 0.0 || time >= 1.0 {
            return time;
        }
        let at = (samples.len() - 1) as f64 * time;
        let first = at.floor();
        let sample = |at: usize| samples.get(at).map_or(10_000.0, |&it| f64::from(it));
        let (from, to) = (sample(first as usize), sample(first as usize + 1));
        (from + (to - from) * (at - first)) / 10_000.0
    }
}

/// How many pixels of the picture the crane of a site is high, if it has one.
pub fn crane_height(intensity: Intensity, stage: Stage) -> Option<f64> {
    if !matches!(stage, Stage::Structure | Stage::Facade) {
        return None;
    }
    match intensity {
        Intensity::Low => None,
        Intensity::Medium => Some(102.0),
        Intensity::High => Some(140.0),
    }
}

/// Where the trolley of a crane is, in pixels of the picture from the middle of the cell,
/// and how far below it the hook hangs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hoist {
    pub trolley: Point,
    pub drop: f64,
}

impl Hoist {
    pub const FRAMES: u32 = 240;

    pub fn at(height: f64, frame: u32) -> Self {
        let time = f64::from(frame % Self::FRAMES);
        let ease = |start: f64, duration: f64| {
            let share = ((time - start) / duration).clamp(0.0, 1.0);
            share * share * (3.0 - 2.0 * share)
        };
        let travel = 14.0 + 38.0 * (ease(60.0, 60.0) - ease(180.0, 60.0));
        Self {
            trolley: Point::new(52.0 - travel, -height + travel / 2.0),
            drop: 10.0
                + 38.0 * (1.0 - ease(0.0, 60.0))
                + 16.0 * (ease(120.0, 30.0) - ease(150.0, 30.0)),
        }
    }
}

/// The colors of the two lights on the roof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beacon {
    RedWhite,
    RedBlue,
    Amber,
}

/// A light on a vehicle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lobe {
    /// From the middle of its cell.
    pub at: Point,
    pub color: u32,
    pub opacity: f64,
}

/// In pictures.
const BEACON_CYCLE: u32 = 40;

impl Beacon {
    /// `None` if the lights are off.
    pub fn of(kind: SavedResponderKind, duty: SavedDuty) -> Option<Self> {
        match (kind, duty) {
            (SavedResponderKind::GarbageTruck, SavedDuty::Servicing) => Some(Self::Amber),
            (SavedResponderKind::GarbageTruck, _) => None,
            (_, SavedDuty::Outbound | SavedDuty::Servicing) => Some(match kind {
                SavedResponderKind::PatrolCar => Self::RedBlue,
                _ => Self::RedWhite,
            }),
            _ => None,
        }
    }

    pub fn frame(ms: f64) -> u32 {
        if ms.is_finite() {
            (f64::max(0.0, ms) * RATE / 1000.0).floor() as u32 % BEACON_CYCLE
        } else {
            0
        }
    }

    /// Without a frame, the lights do not flash.
    pub fn lobes(self, frame: Option<u32>) -> [Lobe; 2] {
        let [left, right] = match self {
            Self::RedWhite => [0xff_786a, 0xf8_e8d6],
            Self::RedBlue => [0xff_786a, 0x82_b6ff],
            Self::Amber => [0xff_bf62, 0xff_bf62],
        };
        let level = |offset: u32| {
            frame.map_or(0.55, |frame| {
                let share = f64::from((frame + offset) % BEACON_CYCLE) / f64::from(BEACON_CYCLE);
                0.15 + 0.68 * (0.5 + 0.5 * sin(share * 2.0 * PI))
            })
        };
        let lobe = |x, color, offset| Lobe {
            at: Point::new(x, -7.6),
            color,
            opacity: level(offset),
        };
        [lobe(-2.0, left, 0), lobe(2.0, right, 10)]
    }
}
