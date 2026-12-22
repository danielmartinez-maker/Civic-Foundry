//! Green land around a cell, and what splits it, from `greenCorridorAt` in
//! `WorldFoundation.ts`.

use crate::terrain::{SurfaceWater, Vegetation};
use crate::world::World;

const RADIUS: usize = 4;
/// Cells in a full sample.
pub const MAX_SAMPLE: usize = (2 * RADIUS + 1) * (2 * RADIUS + 1);
/// Label of cells in no patch.
const NO_PATCH: usize = 0;

/// Codes are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Barrier {
    Road = 1,
    Building = 2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GreenCorridor {
    pub sampled_cells: usize,
    pub green_cells: usize,
    pub patches: usize,
    pub largest_patch: usize,
    /// Size of the patch the chosen cell is in, or 0.
    pub selected_patch: usize,
    /// Best first.
    pub reconnections: Vec<Reconnection>,
}

/// A barrier that separates patches, which would join without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reconnection {
    pub cell: usize,
    pub barrier: Barrier,
    pub patches_joined: usize,
    pub restored_cells: usize,
}

/// A rectangle of the map, with cells numbered by row.
#[derive(Clone, Copy)]
struct Sample {
    left: usize,
    top: usize,
    width: usize,
    count: usize,
    map_width: usize,
}

impl Sample {
    fn map_cell(self, index: usize) -> usize {
        (self.top + index / self.width) * self.map_width + self.left + index % self.width
    }

    fn neighbors(self, index: usize) -> impl Iterator<Item = usize> {
        let column = index % self.width;
        [
            (index >= self.width).then(|| index - self.width),
            (column > 0).then(|| index - 1),
            (column + 1 < self.width).then(|| index + 1),
            (index + self.width < self.count).then(|| index + self.width),
        ]
        .into_iter()
        .flatten()
    }
}

impl World {
    /// `barrier_at` is asked only about cells that would otherwise be green.
    pub fn green_corridor_at(
        &self,
        cell: usize,
        barrier_at: impl Fn(usize) -> Option<Barrier>,
    ) -> GreenCorridor {
        let terrain = self.terrain();
        let grid = terrain.grid;
        let (x, y) = (cell % grid.width, cell / grid.width);
        let (left, top) = (x.saturating_sub(RADIUS), y.saturating_sub(RADIUS));
        let width = (x + RADIUS).min(grid.width - 1) - left + 1;
        let height = (y + RADIUS).min(grid.height - 1) - top + 1;
        let sample = Sample {
            left,
            top,
            width,
            count: width * height,
            map_width: grid.width,
        };

        let mut green = vec![false; sample.count];
        let mut barriers = Vec::new();
        for (index, is_green) in green.iter_mut().enumerate() {
            let near = sample.map_cell(index);
            if terrain.surface_water[near] != SurfaceWater::None as u8
                || terrain.vegetation[near] == Vegetation::None as u8
            {
                continue;
            }
            match barrier_at(near) {
                Some(barrier) => barriers.push((index, barrier)),
                None => *is_green = true,
            }
        }

        let (labels, sizes) = find_patches(sample, &green);
        let mut reconnections: Vec<_> = barriers
            .into_iter()
            .filter_map(|(index, barrier)| reconnection(sample, &labels, &sizes, index, barrier))
            .collect();
        // Stable, so equals stay in map order.
        reconnections.sort_by_key(|point| std::cmp::Reverse(point.restored_cells));
        GreenCorridor {
            sampled_cells: sample.count,
            green_cells: sizes.iter().sum(),
            patches: sizes.len() - 1,
            largest_patch: sizes.iter().copied().max().unwrap_or(0),
            selected_patch: sizes[labels[(y - top) * width + x - left]],
            reconnections,
        }
    }
}

/// Labels each green cell with its patch, and gives the size of each label.
fn find_patches(sample: Sample, green: &[bool]) -> (Vec<usize>, Vec<usize>) {
    let mut labels = vec![NO_PATCH; sample.count];
    let mut sizes = vec![0];
    for start in 0..sample.count {
        if !green[start] || labels[start] != NO_PATCH {
            continue;
        }
        let label = sizes.len();
        let mut size = 0;
        let mut pending = vec![start];
        labels[start] = label;
        while let Some(index) = pending.pop() {
            size += 1;
            for next in sample.neighbors(index) {
                if green[next] && labels[next] == NO_PATCH {
                    labels[next] = label;
                    pending.push(next);
                }
            }
        }
        sizes.push(size);
    }
    (labels, sizes)
}

fn reconnection(
    sample: Sample,
    labels: &[usize],
    sizes: &[usize],
    index: usize,
    barrier: Barrier,
) -> Option<Reconnection> {
    let mut joined: Vec<usize> = sample
        .neighbors(index)
        .map(|near| labels[near])
        .filter(|&label| label != NO_PATCH)
        .collect();
    joined.sort_unstable();
    joined.dedup();
    (joined.len() >= 2).then(|| Reconnection {
        cell: sample.map_cell(index),
        barrier,
        patches_joined: joined.len(),
        restored_cells: 1 + joined.iter().map(|&label| sizes[label]).sum::<usize>(),
    })
}
