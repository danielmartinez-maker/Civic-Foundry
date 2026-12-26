//! Seasons, local heat and warming scenarios.

use prism_domain::math;
use std::f64::consts::PI;

use crate::js_math::{is_safe_integer, max, min, round};
use crate::terrain::{SurfaceWater, Vegetation};
use crate::terrain_generator::Preset;
use crate::world::World;

const TICKS_PER_YEAR: f64 = 600.0;
const TICKS_PER_SEASON: f64 = TICKS_PER_YEAR / 4.0;
const MAX_SCENARIO_YEARS: f64 = 50.0;
const COOLING_PER_METER_C: f64 = -0.0065;
const DEVELOPED_OFFSET_C: f64 = 5.0;
const WATER_OFFSET_C: f64 = -3.5;

/// What sets the weather of a place, whatever its ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Climate {
    pub seed: u32,
    pub preset: Preset,
}

/// Codes are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Season {
    Winter,
    Spring,
    Summer,
    Autumn,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    pub season: Season,
    pub reference_temperature: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalHeat {
    pub cover_offset: f64,
    /// Share of the cell and its neighbors that is built on.
    pub developed_fraction: f64,
    pub air_temperature: f64,
}

/// Illustrative paths only. Codes are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    Baseline,
    Moderate,
    High,
}

/// A future date, and how much warmer a scenario makes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outlook {
    pub target_tick: f64,
    pub warming: f64,
}

/// How warm the time of the year is, from -1, the middle of winter, to 1.
pub fn warmth(tick: f64) -> f64 {
    let phase = tick % TICKS_PER_YEAR;
    -math::cos(2.0 * PI * (phase - TICKS_PER_SEASON / 2.0) / TICKS_PER_YEAR)
}

impl Climate {
    /// Weather at sea level, or `None` unless the tick is whole and the wetness
    /// is between 0 and 1.
    pub fn weather(self, tick: f64, wetness: f64) -> Option<Weather> {
        if tick.fract() != 0.0 || tick < 0.0 || !(0.0..=1.0).contains(&wetness) {
            return None;
        }
        let phase = tick % TICKS_PER_YEAR;
        let season = match (phase / TICKS_PER_SEASON).floor() as u32 {
            0 => Season::Winter,
            1 => Season::Spring,
            2 => Season::Summer,
            _ => Season::Autumn,
        };
        let seasonal = 18.0 + 12.0 * warmth(tick);
        let regional = self.preset.temperature_offset() + (f64::from(self.seed % 9) - 4.0) * 0.25;
        Some(Weather {
            season,
            reference_temperature: round_temperature(seasonal + regional - 2.0 * wetness),
        })
    }
}

impl Preset {
    fn temperature_offset(self) -> f64 {
        match self {
            Self::Plain => 0.0,
            Self::RiverValley => 0.4,
            Self::Basin => 0.8,
            Self::RollingUplands => -0.6,
            Self::RidgeEdge => -1.2,
            Self::CoastalLowland => 0.5,
        }
    }
}

impl Scenario {
    pub fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Baseline,
            1 => Self::Moderate,
            2 => Self::High,
            _ => return None,
        })
    }

    /// `None` unless the ticks are exact and the years are whole and in range.
    pub fn outlook(self, anchor_tick: f64, years: f64) -> Option<Outlook> {
        if !is_safe_integer(anchor_tick)
            || anchor_tick < 0.0
            || years.fract() != 0.0
            || !(0.0..=MAX_SCENARIO_YEARS).contains(&years)
        {
            return None;
        }
        let target_tick = anchor_tick + years * TICKS_PER_YEAR;
        let warming_per_year = match self {
            Self::Baseline => 0.0,
            Self::Moderate => 0.04,
            Self::High => 0.1,
        };
        is_safe_integer(target_tick).then(|| Outlook {
            target_tick,
            warming: round_temperature(years * warming_per_year),
        })
    }
}

impl Outlook {
    pub fn warm(self, temperature: f64) -> f64 {
        if self.warming == 0.0 {
            temperature
        } else {
            round_temperature(temperature + self.warming)
        }
    }
}

impl World {
    /// Heat in a cell from what covers it and its eight neighbors.
    /// `is_developed` is asked only about dry cells.
    pub fn heat_at(
        &self,
        cell: usize,
        reference_temperature: f64,
        is_developed: impl Fn(usize) -> bool,
    ) -> LocalHeat {
        let terrain = self.terrain();
        let grid = terrain.grid;
        let (x, y) = (cell % grid.width, cell / grid.width);
        let (mut cells, mut developed, mut offset) = (0.0, 0.0, 0.0);
        for row in y.saturating_sub(1)..=(y + 1).min(grid.height - 1) {
            for column in x.saturating_sub(1)..=(x + 1).min(grid.width - 1) {
                let near = row * grid.width + column;
                cells += 1.0;
                offset += if terrain.surface_water[near] != SurfaceWater::None as u8 {
                    WATER_OFFSET_C
                } else if is_developed(near) {
                    developed += 1.0;
                    DEVELOPED_OFFSET_C
                } else {
                    plant_offset(terrain.vegetation[near])
                };
            }
        }
        let cover_offset = round_temperature(offset / cells);
        let height_offset = min(
            10.0,
            max(-10.0, COOLING_PER_METER_C * terrain.elevation[cell]),
        );
        LocalHeat {
            cover_offset,
            developed_fraction: developed / cells,
            air_temperature: round_temperature(
                reference_temperature + cover_offset + height_offset,
            ),
        }
    }
}

fn plant_offset(vegetation: u8) -> f64 {
    const GRASS: u8 = Vegetation::Grass as u8;
    const FOREST: u8 = Vegetation::Forest as u8;
    const SCRUB: u8 = Vegetation::Scrub as u8;
    const WETLAND: u8 = Vegetation::Wetland as u8;
    match vegetation {
        GRASS => -0.8,
        FOREST => -2.5,
        SCRUB => -0.5,
        WETLAND => -3.0,
        _ => 0.0,
    }
}

/// To a tenth of a degree, never negative zero.
fn round_temperature(value: f64) -> f64 {
    let rounded = round(value * 10.0) / 10.0;
    if rounded == 0.0 { 0.0 } else { rounded }
}
