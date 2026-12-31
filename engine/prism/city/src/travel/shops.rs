//! Which shops the people of a large city go to, without looking at every shop for every home.

use prism_domain::math;
use prism_world::drainage::Grid;

use super::{FARTHER_SHOP, trips_for};

/// How much all shops pull people from everywhere. A shop pulls by its size, and half as much
/// for each `FARTHER_SHOP` cells, so what a whole column of the map does to a row can be summed
/// up once for all who live in that row.
pub(super) struct Pull {
    grid: Grid,
    /// How much is left after so many cells.
    nearness: Vec<f64>,
    /// By cell: what the shops in its column pull there.
    columns: Vec<f64>,
    /// By column: the shops from top to bottom, with their row and size.
    shops: Vec<Vec<(usize, f64)>>,
}

impl Pull {
    /// `shops` has the cell and size of each.
    pub fn of(grid: Grid, shops: &[(usize, f64)]) -> Self {
        let farthest = grid.width + grid.height;
        let nearness = (0..farthest).map(|cells| math::pow(0.5, cells as f64 / FARTHER_SHOP));
        let nearness: Vec<_> = nearness.collect();
        let mut by_column = vec![Vec::new(); grid.width];
        let mut columns = vec![0.0; grid.len()];
        for &(cell, size) in shops {
            by_column[cell % grid.width].push((cell / grid.width, size));
            columns[cell] += size;
        }
        for shops in &mut by_column {
            shops.sort_unstable_by_key(|it| it.0);
        }
        // From above, row by row, and then from below without what is in the row itself.
        let less = nearness.get(1).copied().unwrap_or(0.0);
        let mut below = columns.clone();
        for cell in grid.width..grid.len() {
            columns[cell] += columns[cell - grid.width] * less;
        }
        for cell in (0..grid.len().saturating_sub(grid.width)).rev() {
            let from_below = below[cell + grid.width] * less;
            columns[cell] += from_below;
            below[cell] += from_below;
        }
        Self {
            grid,
            nearness,
            columns,
            shops: by_column,
        }
    }

    /// Puts shoppers from a home into a few trips, as `bundles` does. `luck` from 0 to 1 decides
    /// who stands for the others, and all shops are as likely as people like them.
    pub fn trips(&self, home: usize, people: f64, luck: f64) -> Vec<(usize, f64)> {
        let width = self.grid.width;
        let (x, y) = (home % width, home / width);
        let row = &self.columns[y * width..(y + 1) * width];
        let pull = |column: usize| row[column] * self.nearness[column.abs_diff(x)];
        let all = (0..width).fold(0.0, |sum, column| sum + pull(column));
        let mut trips: Vec<(usize, f64)> = Vec::new();
        if all <= 0.0 {
            return trips;
        }
        let count = trips_for(people);
        let each = all / count;
        let mut next = luck * each;
        let mut passed = 0.0;
        for column in 0..width {
            let end = passed + pull(column);
            if next >= end {
                passed = end;
                continue;
            }
            let Some(&(last, _)) = self.shops[column].last() else {
                continue;
            };
            for &(shop, size) in &self.shops[column] {
                passed +=
                    size * self.nearness[shop.abs_diff(y)] * self.nearness[column.abs_diff(x)];
                // The sum of a column may differ in its last digits.
                let until = if shop == last { end } else { passed };
                while next < until {
                    next += each;
                    let cell = shop * width + column;
                    match trips.last_mut() {
                        Some(trip) if trip.0 == cell => trip.1 += people / count,
                        _ => trips.push((cell, people / count)),
                    }
                }
            }
            passed = end;
        }
        trips
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use prism_world::random::SeededRandom;

    use super::*;
    use crate::travel::MOST_TRIPS;

    const GRID: Grid = Grid {
        width: 30,
        height: 20,
    };

    #[test]
    fn all_shops_are_as_likely_as_people_like_them() {
        let mut random = SeededRandom::new(5);
        let mut shops: Vec<(usize, f64)> = Vec::new();
        for cell in 0..GRID.len() {
            if random.next_below(12) == 0 {
                shops.push((cell, 1.0 + random.next_below(9) as f64));
            }
        }
        let pull = Pull::of(GRID, &shops);
        for (home, people) in [(0, 3.0), (314, 25.0), (GRID.len() - 1, 90.0)] {
            let liking = |&(shop, size): &(usize, f64)| {
                let far = (shop % 30).abs_diff(home % 30) + (shop / 30).abs_diff(home / 30);
                size * math::pow(0.5, far as f64 / FARTHER_SHOP)
            };
            let all: f64 = shops.iter().map(liking).sum();
            let mut seen = BTreeMap::new();
            for round in 0..20_000 {
                let trips = pull.trips(home, people, (f64::from(round) + 0.5) / 20_000.0);
                assert!(!trips.is_empty() && trips.len() <= MOST_TRIPS as usize);
                let sum: f64 = trips.iter().map(|it| it.1).sum();
                assert!((sum - people).abs() < 1e-9);
                for (shop, people) in trips {
                    *seen.entry(shop).or_insert(0.0) += people / 20_000.0;
                }
            }
            for shop in &shops {
                let expected = people * liking(shop) / all;
                let went = seen.get(&shop.0).copied().unwrap_or(0.0);
                let error = (went - expected).abs();
                assert!(error < people * 0.001, "{shop:?}: {went}, not {expected}");
            }
        }
    }

    #[test]
    fn nobody_goes_shopping_without_shops() {
        assert!(Pull::of(GRID, &[]).trips(7, 10.0, 0.5).is_empty());
        let one = Pull::of(GRID, &[(599, 2.0)]);
        assert_eq!(one.trips(0, 35.0, 0.999_999), [(599, 35.0)]);
    }
}
