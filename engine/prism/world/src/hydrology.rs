//! Watersheds, channels and flood risk, from `WatershedModel.ts` and
//! `HydrologyModel.ts`.

use crate::drainage::{
    DrainageError, Grid, build_receivers, downstream_order, receiver_index, resolve_depressions,
};
use crate::js_math::{clamp01, max, min};
use crate::js_number::to_fixed;
use crate::terrain::Terrain;
use prism_domain::math;

/// Marks a watershed without a channel.
pub const NO_CHANNEL: i32 = -1;

#[derive(Clone, Debug, PartialEq)]
pub struct Hydrology {
    pub conditioned_elevation: Vec<f64>,
    pub receiver: Vec<i32>,
    /// Cells from upstream to downstream.
    pub order: Vec<u32>,
    /// Upstream cells, including the cell itself.
    pub accumulation: Vec<f64>,
    /// Position of each cell's watershed in `watersheds`.
    pub watershed: Vec<u32>,
    pub susceptibility: Vec<f64>,
    /// Channel capacity in cubic meters, or NaN where there is no channel.
    pub channel_capacity: Vec<f64>,
    pub watersheds: Watersheds,
}

/// Watersheds in ascending outlet order. All columns have the same length.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Watersheds {
    pub outlet: Vec<u32>,
    pub members: Vec<u32>,
    /// Cell where the largest channel starts, or `NO_CHANNEL`.
    pub primary_channel: Vec<i32>,
}

impl Hydrology {
    pub fn build(terrain: &Terrain) -> Result<Self, DrainageError> {
        let grid = terrain.grid;
        let conditioned_elevation =
            resolve_depressions(grid, &terrain.elevation, &terrain.surface_water);
        let receiver = build_receivers(grid, &conditioned_elevation, &terrain.surface_water)?;
        let order = downstream_order(&receiver)?;
        let accumulation = accumulate(&receiver, &order)?;
        let (watershed, mut watersheds) = group_by_outlet(&receiver, &order)?;
        let channel_capacity = find_channels(terrain.meters_per_cell, &receiver, &accumulation);
        assign_primary_channels(
            &mut watersheds,
            &watershed,
            &channel_capacity,
            &accumulation,
        );
        let susceptibility = susceptibility(
            &conditioned_elevation,
            &accumulation,
            &channel_proximity(grid, &receiver, &channel_capacity),
        );
        Ok(Self {
            conditioned_elevation,
            receiver,
            order,
            accumulation,
            watershed,
            susceptibility,
            channel_capacity,
            watersheds,
        })
    }
}

fn accumulate(receiver: &[i32], order: &[u32]) -> Result<Vec<f64>, DrainageError> {
    let mut accumulation = vec![1.0; receiver.len()];
    for &index in order {
        let index = index as usize;
        if let Some(target) = receiver_index(receiver[index], receiver.len())? {
            accumulation[target] += accumulation[index];
        }
    }
    Ok(accumulation)
}

fn group_by_outlet(
    receiver: &[i32],
    order: &[u32],
) -> Result<(Vec<u32>, Watersheds), DrainageError> {
    let mut watershed = vec![0; receiver.len()];
    let mut watersheds = Watersheds::default();
    for (index, &target) in receiver.iter().enumerate() {
        if receiver_index(target, receiver.len())?.is_none() {
            watershed[index] = watersheds.outlet.len() as u32;
            watersheds.outlet.push(index as u32);
        }
    }
    watersheds.members = vec![0; watersheds.outlet.len()];
    watersheds.primary_channel = vec![NO_CHANNEL; watersheds.outlet.len()];
    // Downstream cells first, so each receiver is already settled.
    for &index in order.iter().rev() {
        let index = index as usize;
        if let Some(target) = receiver_index(receiver[index], receiver.len())? {
            watershed[index] = watershed[target];
        }
        watersheds.members[watershed[index] as usize] += 1;
    }
    Ok((watershed, watersheds))
}

fn find_channels(meters_per_cell: f64, receiver: &[i32], accumulation: &[f64]) -> Vec<f64> {
    let threshold = max(12.0, (receiver.len() as f64 * 0.015).floor());
    let cell_area = meters_per_cell * meters_per_cell;
    receiver
        .iter()
        .zip(accumulation)
        .map(|(&target, &cells)| {
            if target < 0 || cells < threshold {
                f64::NAN
            } else {
                to_fixed(cell_area * 0.02 * cells.sqrt(), 6)
            }
        })
        .collect()
}

fn assign_primary_channels(
    watersheds: &mut Watersheds,
    watershed: &[u32],
    channel_capacity: &[f64],
    accumulation: &[f64],
) {
    for (index, capacity) in channel_capacity.iter().enumerate() {
        if capacity.is_nan() {
            continue;
        }
        let primary = &mut watersheds.primary_channel[watershed[index] as usize];
        let is_larger = usize::try_from(*primary).map_or(true, |current| {
            accumulation[index] > accumulation[current]
                || (accumulation[index] == accumulation[current]
                    && channel_label(index) < channel_label(current))
        });
        if is_larger {
            *primary = index as i32;
        }
    }
}

/// TypeScript breaks ties on the text ID, which stops following numeric order
/// once an index needs more than six digits.
fn channel_label(index: usize) -> String {
    format!("{index:06}")
}

/// 3 on a channel endpoint, falling to 0 three cells away.
fn channel_proximity(grid: Grid, receiver: &[i32], channel_capacity: &[f64]) -> Vec<u8> {
    let mut proximity = vec![0; grid.len()];
    for (from, capacity) in channel_capacity.iter().enumerate() {
        if capacity.is_nan() {
            continue;
        }
        for endpoint in [from, receiver[from] as usize] {
            let (x, y) = (endpoint % grid.width, endpoint / grid.width);
            for near_y in y.saturating_sub(2)..=(y + 2).min(grid.height - 1) {
                for near_x in x.saturating_sub(2)..=(x + 2).min(grid.width - 1) {
                    let distance = near_x.abs_diff(x).max(near_y.abs_diff(y));
                    let cell = &mut proximity[near_y * grid.width + near_x];
                    *cell = (*cell).max(3 - distance as u8);
                }
            }
        }
    }
    proximity
}

fn susceptibility(conditioned: &[f64], accumulation: &[f64], proximity: &[u8]) -> Vec<f64> {
    let lowest = conditioned.iter().copied().fold(f64::INFINITY, min);
    let highest = conditioned.iter().copied().fold(f64::NEG_INFINITY, max);
    let range = max(1e-9, highest - lowest);
    let most_cells = math::log1p(accumulation.iter().copied().fold(1.0, max));
    conditioned
        .iter()
        .zip(accumulation)
        .zip(proximity)
        .map(|((&elevation, &cells), &proximity)| {
            let accumulation_factor = math::log1p(cells) / most_cells;
            let lowland_factor = 1.0 - (elevation - lowest) / range;
            let channel_factor = match proximity {
                3 => 1.0,
                2 => 0.65,
                1 => 0.3,
                _ => 0.0,
            };
            to_fixed(
                clamp01(accumulation_factor * 0.52 + lowland_factor * 0.3 + channel_factor * 0.18),
                6,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_channels_break_ties_on_the_text_label() {
        assert!(channel_label(12) < channel_label(100));
        assert!(channel_label(1_000_000) < channel_label(999_999));
    }

    #[test]
    fn every_cell_belongs_to_one_watershed() {
        let receiver = [1, 2, -1, 4, -1];
        let order = downstream_order(&receiver).unwrap();
        let (watershed, watersheds) = group_by_outlet(&receiver, &order).unwrap();
        assert_eq!(watershed, [0, 0, 0, 1, 1]);
        assert_eq!(watersheds.outlet, [2, 4]);
        assert_eq!(watersheds.members, [3, 2]);
        assert_eq!(
            accumulate(&receiver, &order).unwrap(),
            [1.0, 2.0, 3.0, 1.0, 2.0]
        );
    }
}
