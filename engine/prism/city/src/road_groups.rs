//! Which roads are connected, from `buildRoadComponentIndex` in
//! `UtilitySystem.ts`. Power and water follow the roads.

use prism_world::drainage::Grid;

use crate::roads::Roads;

#[derive(Clone, Debug, PartialEq)]
pub struct RoadGroups {
    grid: Grid,
    /// The group of the road at each map cell. Groups are numbered by their
    /// first cell, row by row.
    of_cell: Vec<Option<usize>>,
    count: usize,
}

impl RoadGroups {
    pub fn build(roads: &Roads, grid: Grid) -> Self {
        let has_road = |cell: usize| roads.cells()[cell].is_some();
        let mut of_cell = vec![None; grid.len()];
        let mut count = 0;
        let mut waiting = Vec::new();
        for start in 0..grid.len() {
            if !has_road(start) || of_cell[start].is_some() {
                continue;
            }
            of_cell[start] = Some(count);
            waiting.push(start);
            while let Some(cell) = waiting.pop() {
                for next in grid.sides(cell) {
                    if has_road(next) && of_cell[next].is_none() {
                        of_cell[next] = Some(count);
                        waiting.push(next);
                    }
                }
            }
            count += 1;
        }
        Self {
            grid,
            of_cell,
            count,
        }
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// The group of the road at a cell.
    pub fn at(&self, cell: usize) -> Option<usize> {
        self.of_cell[cell]
    }

    /// The groups with a road beside a cell, in order.
    pub fn beside(&self, cell: usize) -> Vec<usize> {
        let mut groups: Vec<_> = self
            .grid
            .sides(cell)
            .filter_map(|side| self.of_cell[side])
            .collect();
        groups.sort_unstable();
        groups.dedup();
        groups
    }
}

/// The group with the largest amount, and the first of those that tie.
pub fn largest<T: PartialOrd>(groups: &[usize], amounts: &[T]) -> Option<usize> {
    let (&first, others) = groups.split_first()?;
    Some(others.iter().fold(first, |best, &group| {
        if amounts[group] > amounts[best] {
            group
        } else {
            best
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::RoadKind;

    #[test]
    fn roads_that_only_touch_at_corners_are_apart() {
        let map = "##..\n..#.\n.##.";
        let cells = map.chars().filter(|&c| c != '\n');
        let roads = Roads::from_cells(
            cells
                .map(|c| (c == '#').then_some(RoadKind::Local))
                .collect(),
        );
        let grid = Grid {
            width: 4,
            height: 3,
        };
        let groups = RoadGroups::build(&roads, grid);
        assert_eq!(groups.count(), 2);
        assert_eq!(groups.beside(2), [0, 1]);
        assert_eq!(groups.beside(7), [1]);
        assert!(groups.beside(3).is_empty());
        assert_eq!(largest(&[0, 1], &[5, 5]), Some(0));
        assert_eq!(largest(&[0, 1], &[4, 5]), Some(1));
    }
}
