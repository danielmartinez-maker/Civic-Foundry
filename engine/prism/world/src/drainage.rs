//! Where water flows, from `DepressionResolver.ts` and `DrainageGraph.ts`.

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use crate::js_math::max;

/// Marks a cell that drains off the map or into open water.
pub const NO_RECEIVER: i32 = -1;

const EPSILON: f64 = 1e-9;
const D8_CLOCKWISE: [(isize, isize); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrainageError {
    /// A receiver index is outside the map.
    Receiver,
    /// Receivers form a loop.
    Cycle,
    /// A flat area has no way out. Resolve depressions first.
    UndrainedFlat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub width: usize,
    pub height: usize,
}

impl Grid {
    pub fn len(self) -> usize {
        self.width * self.height
    }

    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// The cell at coordinates from outside, which may not be on the map.
    pub fn cell_at(self, x: f64, y: f64) -> Option<usize> {
        let on_map =
            |value: f64, size: usize| value.fract() == 0.0 && value >= 0.0 && value < size as f64;
        (on_map(x, self.width) && on_map(y, self.height))
            .then(|| y as usize * self.width + x as usize)
    }

    pub fn is_boundary(self, index: usize) -> bool {
        let (x, y) = (index % self.width, index / self.width);
        x == 0 || y == 0 || x == self.width - 1 || y == self.height - 1
    }

    /// The up to four cells that share a side with a cell.
    pub fn sides(self, index: usize) -> impl Iterator<Item = usize> {
        self.neighbors(index)
            .filter_map(|(neighbor, is_diagonal)| (!is_diagonal).then_some(neighbor))
    }

    /// Neighbors clockwise from north, each with whether it is diagonal.
    fn neighbors(self, index: usize) -> impl Iterator<Item = (usize, bool)> {
        let (x, y) = (index % self.width, index / self.width);
        D8_CLOCKWISE
            .into_iter()
            .enumerate()
            .filter_map(move |(order, (dx, dy))| {
                let nx = x.checked_add_signed(dx).filter(|x| *x < self.width)?;
                let ny = y.checked_add_signed(dy).filter(|y| *y < self.height)?;
                Some((ny * self.width + nx, order % 2 == 1))
            })
    }
}

/// A cell waiting to spill. The heap yields the lowest elevation first, then
/// the lowest index.
#[derive(PartialEq)]
struct Spill {
    elevation: f64,
    index: usize,
}

impl Eq for Spill {}

impl Ord for Spill {
    fn cmp(&self, other: &Self) -> Ordering {
        // Elevations are finite. `partial_cmp` treats -0 and 0 as equal, as
        // TypeScript does; `total_cmp` would not.
        other
            .elevation
            .partial_cmp(&self.elevation)
            .unwrap_or(Ordering::Equal)
            .then_with(|| other.index.cmp(&self.index))
    }
}

impl PartialOrd for Spill {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Raises enclosed low ground until every cell can drain. Elevations must be
/// finite. `water` is nonzero on permanent open water.
pub fn resolve_depressions(grid: Grid, elevation: &[f64], water: &[u8]) -> Vec<f64> {
    let mut conditioned = elevation.to_vec();
    let mut visited = vec![false; grid.len()];
    let mut heap = BinaryHeap::new();
    for index in 0..grid.len() {
        if grid.is_boundary(index) || water[index] != 0 {
            visited[index] = true;
            heap.push(Spill {
                elevation: elevation[index],
                index,
            });
        }
    }
    while let Some(spill) = heap.pop() {
        for (neighbor, _) in grid.neighbors(spill.index) {
            if visited[neighbor] {
                continue;
            }
            visited[neighbor] = true;
            conditioned[neighbor] = max(elevation[neighbor], spill.elevation);
            heap.push(Spill {
                elevation: conditioned[neighbor],
                index: neighbor,
            });
        }
    }
    conditioned
}

/// Picks the cell each cell drains to: steepest descent, or across flats toward
/// the nearest way out.
pub fn build_receivers(
    grid: Grid,
    conditioned: &[f64],
    water: &[u8],
) -> Result<Vec<i32>, DrainageError> {
    const UNRANKED: u32 = u32::MAX;
    let count = grid.len();
    let mut receiver = vec![NO_RECEIVER; count];
    // Steps across flat ground to a cell that already has a way out.
    let mut rank = vec![UNRANKED; count];
    let mut queue = Vec::with_capacity(count);
    for index in 0..count {
        let is_outlet = grid.is_boundary(index) || water[index] != 0;
        let steepest = if is_outlet {
            None
        } else {
            steepest_descent(grid, conditioned, index)
        };
        if let Some(lower) = steepest {
            receiver[index] = lower as i32;
        }
        if is_outlet || steepest.is_some() {
            rank[index] = 0;
            queue.push(index);
        }
    }

    let level = |a: usize, b: usize| (conditioned[a] - conditioned[b]).abs() <= EPSILON;
    let mut head = 0;
    while let Some(&current) = queue.get(head) {
        head += 1;
        for (neighbor, _) in grid.neighbors(current) {
            if rank[neighbor] == UNRANKED && level(neighbor, current) {
                rank[neighbor] = rank[current] + 1;
                queue.push(neighbor);
            }
        }
    }

    for index in 0..count {
        if rank[index] == 0 {
            continue;
        }
        // An unranked cell has no neighbor one step closer to a way out.
        let toward_exit = rank[index] - 1;
        let next = grid
            .neighbors(index)
            .find(|(neighbor, _)| level(*neighbor, index) && rank[*neighbor] == toward_exit)
            .ok_or(DrainageError::UndrainedFlat)?;
        receiver[index] = next.0 as i32;
    }
    Ok(receiver)
}

fn steepest_descent(grid: Grid, conditioned: &[f64], index: usize) -> Option<usize> {
    let mut best = None;
    let mut best_gradient = f64::NEG_INFINITY;
    for (neighbor, diagonal) in grid.neighbors(index) {
        let drop = conditioned[index] - conditioned[neighbor];
        if drop <= EPSILON {
            continue;
        }
        let gradient = drop
            / if diagonal {
                std::f64::consts::SQRT_2
            } else {
                1.0
            };
        if gradient > best_gradient + EPSILON {
            best_gradient = gradient;
            best = Some(neighbor);
        }
    }
    best
}

pub fn receiver_index(receiver: i32, count: usize) -> Result<Option<usize>, DrainageError> {
    if receiver == NO_RECEIVER {
        return Ok(None);
    }
    usize::try_from(receiver)
        .ok()
        .filter(|index| *index < count)
        .map(Some)
        .ok_or(DrainageError::Receiver)
}

/// Orders cells from upstream to downstream, always taking the lowest-numbered
/// ready cell. That order decides floating-point rounding, so it must match
/// TypeScript.
pub fn downstream_order(receiver: &[i32]) -> Result<Vec<u32>, DrainageError> {
    let count = receiver.len();
    let mut waiting_on = vec![0_u32; count];
    for &target in receiver {
        if let Some(target) = receiver_index(target, count)? {
            waiting_on[target] += 1;
        }
    }
    let mut ready: BinaryHeap<Reverse<usize>> = (0..count)
        .filter(|index| waiting_on[*index] == 0)
        .map(Reverse)
        .collect();
    let mut order = Vec::with_capacity(count);
    while let Some(Reverse(index)) = ready.pop() {
        order.push(index as u32);
        if let Some(target) = receiver_index(receiver[index], count)? {
            waiting_on[target] -= 1;
            if waiting_on[target] == 0 {
                ready.push(Reverse(target));
            }
        }
    }
    if order.len() == count {
        Ok(order)
    } else {
        Err(DrainageError::Cycle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: Grid = Grid {
        width: 5,
        height: 5,
    };

    fn bowl() -> Vec<f64> {
        let mut elevation = vec![9.0; GRID.len()];
        for index in [6, 7, 8, 11, 12, 13, 16, 17, 18] {
            elevation[index] = 2.0;
        }
        elevation[10] = 4.0;
        elevation
    }

    #[test]
    fn a_bowl_fills_to_its_lowest_rim_and_drains_there() {
        let dry = vec![0; GRID.len()];
        let conditioned = resolve_depressions(GRID, &bowl(), &dry);
        assert_eq!(conditioned[12], 4.0);
        let receiver = build_receivers(GRID, &conditioned, &dry).unwrap();
        // Cells 6, 11 and 16 are equally close to the exit. Clockwise from
        // north, 16 comes first.
        assert_eq!(receiver[12], 16);
        assert_eq!(receiver[16], 10);
        assert_eq!(receiver[10], NO_RECEIVER);
        assert_eq!(downstream_order(&receiver).unwrap().len(), GRID.len());
    }

    #[test]
    fn an_unfilled_bowl_is_rejected() {
        let dry = vec![0; GRID.len()];
        assert_eq!(
            build_receivers(GRID, &bowl(), &dry),
            Err(DrainageError::UndrainedFlat)
        );
    }

    #[test]
    fn lower_ready_cells_go_first() {
        assert_eq!(
            downstream_order(&[2, 2, NO_RECEIVER, 0]),
            Ok(vec![1, 3, 0, 2])
        );
        assert_eq!(downstream_order(&[1, 0]), Err(DrainageError::Cycle));
        assert_eq!(downstream_order(&[7]), Err(DrainageError::Receiver));
    }
}
