//! New ground from a seed, from `TerrainGenerator.ts` and `WorldGenerator.ts`.
//! Scenario overrides and imported elevation maps are not supported.

use prism_domain::math;
use std::f64::consts::{FRAC_1_SQRT_2, PI};

use prism_domain::world::raster::TerrainRaster;

use crate::js_math::{max, min};
use crate::js_number::to_fixed;
use crate::random::SeededRandom;
use crate::soil::SoilClass;
use crate::terrain::{InvalidTerrain, SurfaceWater, Terrain, Vegetation, preparation_multiplier};

/// Codes follow `WORLD_FORM_PRESETS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Plain,
    RiverValley,
    Basin,
    RollingUplands,
    RidgeEdge,
    CoastalLowland,
}

impl Preset {
    pub fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Plain,
            1 => Self::RiverValley,
            2 => Self::Basin,
            3 => Self::RollingUplands,
            4 => Self::RidgeEdge,
            5 => Self::CoastalLowland,
            _ => return None,
        })
    }
}

/// Random streams that shape a new world. Their states continue after
/// generation, so the caller can keep them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Streams {
    pub topography: SeededRandom,
    pub soils: SeededRandom,
    pub groundwater: SeededRandom,
    pub vegetation: SeededRandom,
    pub boundaries: SeededRandom,
}

impl Streams {
    pub fn new(seed: u32) -> Self {
        Self {
            topography: SeededRandom::stream(seed, "world.topography"),
            soils: SeededRandom::stream(seed, "world.soils"),
            groundwater: SeededRandom::stream(seed, "world.groundwater"),
            vegetation: SeededRandom::stream(seed, "world.vegetation"),
            boundaries: SeededRandom::stream(seed, "world.boundaries"),
        }
    }
}

struct Octave {
    frequency: f64,
    amplitude: f64,
    phase_x: f64,
    phase_y: f64,
    phase_diagonal: f64,
}

/// The large-scale shape, before soils and water.
struct Relief {
    preset: Preset,
    octaves: [Octave; 4],
    river_phase: f64,
}

pub fn generate(
    streams: &mut Streams,
    width: usize,
    height: usize,
    meters_per_cell: f64,
    preset: Preset,
) -> Result<Terrain, InvalidTerrain> {
    let mut terrain = Terrain::blank(width, height, meters_per_cell)?;
    let relief = Relief::new(preset, &mut streams.topography);
    let position = |cell: usize, cells: usize| {
        if cells == 1 {
            0.5
        } else {
            cell as f64 / (cells - 1) as f64
        }
    };
    for (index, elevation) in terrain.elevation.iter_mut().enumerate() {
        let (x, y) = (index % width, index / width);
        *elevation = to_fixed(relief.elevation(position(x, width), position(y, height)), 6);
    }
    if preset == Preset::CoastalLowland {
        let coast_starts_at = (width as f64 * 0.9).ceil();
        for (index, water) in terrain.surface_water.iter_mut().enumerate() {
            if (index % width) as f64 >= coast_starts_at {
                *water = SurfaceWater::Coast as u8;
            }
        }
    }
    cover(&mut terrain, streams, preset);
    Ok(terrain)
}

/// Uses imported heights and water instead of making them up. The land form is
/// a plain, as in the game.
pub fn import(streams: &mut Streams, raster: &TerrainRaster) -> Result<Terrain, InvalidTerrain> {
    let mut terrain = Terrain::blank(raster.width, raster.height, raster.meters_per_cell)?;
    if raster.elevation.len() != terrain.grid.len() || raster.water.len() != terrain.grid.len() {
        return Err(InvalidTerrain);
    }
    // Unused, but drawn so that the stream ends where the game leaves it.
    Relief::new(Preset::Plain, &mut streams.topography);
    terrain.elevation.clone_from(&raster.elevation);
    for (code, water) in terrain.surface_water.iter_mut().zip(&raster.water) {
        *code = SurfaceWater::from(*water) as u8;
    }
    cover(&mut terrain, streams, Preset::Plain);
    Ok(terrain)
}

/// Works out slopes, soils and plants for heights and water already in place.
fn cover(terrain: &mut Terrain, streams: &mut Streams, preset: Preset) {
    let width = terrain.grid.width;
    let lowest = terrain.elevation.iter().copied().fold(f64::INFINITY, min);
    let highest = terrain
        .elevation
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, max);
    let range = max(1e-9, highest - lowest);

    for index in 0..terrain.grid.len() {
        let (x, y) = (index % width, index / width);
        let (slope, aspect) = terrain.slope_and_aspect(x, y);
        let height_share = (terrain.elevation[index] - lowest) / range;
        let across = x as f64 / max(1.0, width as f64 - 1.0);
        let groundwater = groundwater_depth(preset, height_share, across, &mut streams.groundwater);

        let soils = &mut streams.soils;
        let soil = choose_soil(slope, groundwater, height_share, soils);
        let deposit = if soil == SoilClass::Alluvium {
            1.4
        } else {
            0.0
        };
        let soil_depth = to_fixed(0.6 + soils.next_f64() * 3.8 + deposit, 5);
        let bedrock_depth = to_fixed(1.5 + soils.next_f64() * 10.0 + soil_depth * 0.6, 5);
        let bearing_capacity = to_fixed(
            soil.bearing_capacity_kpa() * (0.9 + soils.next_f64() * 0.2),
            5,
        );
        let vegetation = choose_vegetation(
            terrain.surface_water[index],
            groundwater,
            slope,
            &mut streams.vegetation,
        );

        terrain.slope[index] = slope;
        terrain.aspect[index] = aspect;
        terrain.soil[index] = soil as u8;
        terrain.soil_depth[index] = soil_depth;
        terrain.bearing_capacity[index] = bearing_capacity;
        terrain.bedrock_depth[index] = bedrock_depth;
        terrain.groundwater_depth[index] = groundwater;
        terrain.vegetation[index] = vegetation as u8;
        terrain.preparation[index] = preparation_multiplier(terrain, index, 0.0);
    }
    // Allowed everywhere. `World` leaves out what is wet or steep.
    terrain.buildable.fill(1);
}

impl Relief {
    fn new(preset: Preset, random: &mut SeededRandom) -> Self {
        let mut phase = || random.next_f64() * PI * 2.0;
        // Array elements are evaluated in order, as the phases must be drawn.
        let octaves =
            [(1.0, 0.0), (2.0, 1.0), (4.0, 2.0), (8.0, 3.0)].map(|(frequency, step)| Octave {
                frequency,
                amplitude: 1.0 / math::pow(1.9, step),
                phase_x: phase(),
                phase_y: phase(),
                phase_diagonal: phase(),
            });
        let river_phase = phase();
        Self {
            preset,
            octaves,
            river_phase,
        }
    }

    fn noise(&self, nx: f64, ny: f64) -> f64 {
        let mut value = 0.0;
        let mut weight = 0.0;
        for octave in &self.octaves {
            let f = octave.frequency * PI * 2.0;
            let component = math::sin(nx * f + octave.phase_x) * 0.48
                + math::cos(ny * f + octave.phase_y) * 0.37
                + math::sin((nx + ny) * f * 0.67 + octave.phase_diagonal) * 0.15;
            value += component * octave.amplitude;
            weight += octave.amplitude;
        }
        value / weight
    }

    fn elevation(&self, nx: f64, ny: f64) -> f64 {
        let noise = self.noise(nx, ny);
        let (dx, dy) = (nx - 0.5, ny - 0.5);
        let radial = min(1.0, math::hypot(dx, dy) / FRAC_1_SQRT_2);
        match self.preset {
            Preset::Plain => 95.0 + noise * 8.0,
            Preset::RiverValley => {
                let river_x = 0.5 + math::sin(ny * PI * 2.0 + self.river_phase) * 0.08;
                let distance = (nx - river_x).abs();
                135.0 + noise * 18.0 + (0.5 - ny) * 12.0
                    - math::exp(-(distance * distance) / 0.012) * 58.0
            }
            Preset::Basin => 78.0 + radial * 62.0 + noise * 16.0,
            Preset::RollingUplands => 118.0 + noise * 34.0 + radial * 8.0,
            Preset::RidgeEdge => 92.0 + (1.0 - nx) * 78.0 + noise * 22.0,
            Preset::CoastalLowland => 8.0 + (1.0 - nx) * 95.0 + noise * 10.0 + dy * 4.0,
        }
    }
}

fn groundwater_depth(
    preset: Preset,
    height_share: f64,
    across: f64,
    random: &mut SeededRandom,
) -> f64 {
    let depth = 1.2 + random.next_f64() * 8.5 + height_share * 2.5;
    let adjusted = match preset {
        Preset::RiverValley => max(0.35, depth - 2.2 * (1.0 - (across - 0.5).abs() * 2.0)),
        Preset::CoastalLowland => max(0.25, depth - across * 4.5),
        _ => depth,
    };
    to_fixed(adjusted, 5)
}

fn choose_soil(
    slope: f64,
    groundwater: f64,
    height_share: f64,
    random: &mut SeededRandom,
) -> SoilClass {
    let roll = random.next_f64();
    if slope > 0.48 || height_share > 0.88 {
        SoilClass::Rock
    } else if groundwater < 0.9 && height_share < 0.4 {
        if roll < 0.28 {
            SoilClass::Peat
        } else {
            SoilClass::Alluvium
        }
    } else if height_share < 0.28 && roll < 0.42 {
        SoilClass::Alluvium
    } else if roll < 0.16 {
        SoilClass::Gravel
    } else if roll < 0.36 {
        SoilClass::Sand
    } else if roll < 0.68 {
        SoilClass::Loam
    } else {
        SoilClass::Clay
    }
}

/// Draws from the stream only on dry ground, as TypeScript does.
fn choose_vegetation(
    water: u8,
    groundwater: f64,
    slope: f64,
    random: &mut SeededRandom,
) -> Vegetation {
    const NONE: u8 = SurfaceWater::None as u8;
    const COAST: u8 = SurfaceWater::Coast as u8;
    match water {
        NONE => {}
        COAST => return Vegetation::None,
        _ => return Vegetation::Wetland,
    }
    if groundwater < 1.2 && slope < 0.2 {
        return Vegetation::Wetland;
    }
    let roll = random.next_f64();
    if roll < 0.18 && slope < 0.45 {
        Vegetation::Forest
    } else if roll < 0.36 {
        Vegetation::Scrub
    } else {
        Vegetation::Grass
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ground_is_valid_and_repeatable() {
        for code in 0..6 {
            let preset = Preset::from_code(code).unwrap();
            let run = || {
                let mut streams = Streams::new(42);
                let terrain = generate(&mut streams, 24, 18, 30.0, preset).unwrap();
                (streams, terrain)
            };
            let first = run();
            assert_eq!(first.1.validate(), Ok(()));
            assert_eq!(first, run());
        }
        assert_eq!(Preset::from_code(6), None);
    }
}
