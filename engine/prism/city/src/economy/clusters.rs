//! Firms of one trade that are near each other. They share suppliers and know-how, so they
//! make more, and others of their trade want to be there too.
//!
//! Nothing is kept: clusters follow from where firms are now.

use std::collections::BTreeMap;
use std::sync::Arc;

use prism_domain::economy::Sector;
use prism_world::js_math::clamp01;

use crate::economy::names::FirmNumber;

/// Firms that are this many cells away are of no use to each other, and closer ones the
/// more the closer they are.
pub const REACH: f64 = 10.0;
/// So many firms next door are as good as any number.
const ENOUGH: f64 = 3.0;
/// How much more a firm makes in the best cluster.
pub const GAIN: f64 = 0.15;
/// How much of a fit of all workers a founder would give for the best cluster.
pub const PULL: f64 = 0.2;

/// Shops and hotels live from those who are near, and not from each other.
pub fn can_cluster(sector: Sector) -> bool {
    !matches!(sector, Sector::Retail | Sector::Hospitality)
}

/// An open firm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub number: FirmNumber,
    pub sector: Sector,
    pub column: usize,
    pub row: usize,
}

impl Place {
    /// How near another firm is, from 0 to 1.
    fn nearness(&self, other: &Self) -> f64 {
        let columns = self.column.abs_diff(other.column) as f64;
        let rows = self.row.abs_diff(other.row) as f64;
        clamp01(1.0 - prism_domain::math::hypot(columns, rows) / REACH)
    }
}

/// Open firms that can cluster, by where they are, so that nobody has to look at all of them.
#[derive(Clone, Debug, Default)]
pub struct Trades {
    /// By trade and square of the map, as wide as firms can be of use. In the order of their
    /// numbers.
    squares: BTreeMap<(Sector, usize, usize), Vec<Place>>,
}

impl Trades {
    pub fn of(places: impl IntoIterator<Item = Place>) -> Self {
        let mut trades = Self::default();
        for place in places {
            trades.add(place);
        }
        trades
    }

    pub fn add(&mut self, place: Place) {
        if !can_cluster(place.sector) {
            return;
        }
        let [column, row] = square_of(&place);
        let here = self.squares.entry((place.sector, column, row)).or_default();
        let at = here.partition_point(|it| it.number < place.number);
        here.insert(at, place);
    }

    /// The other firms of its trade that are of use to a firm, in the order of their numbers, and
    /// how near they are.
    fn near(&self, firm: &Place) -> Vec<(&Place, f64)> {
        let mut near: Vec<_> = self.around(firm).collect();
        // The sum of many numbers depends on their order.
        near.sort_unstable_by_key(|it| it.0.number);
        near
    }

    /// The same in any order.
    fn around(&self, firm: &Place) -> impl Iterator<Item = (&Place, f64)> {
        let firm = *firm;
        let [column, row] = square_of(&firm);
        let rows = row.saturating_sub(1)..=row + 1;
        let squares = rows.flat_map(move |row| {
            let columns = column.saturating_sub(1)..=column + 1;
            columns.filter_map(move |column| self.squares.get(&(firm.sector, column, row)))
        });
        let others = squares.flatten().filter(move |it| it.number != firm.number);
        let others = others.map(move |it| (it, firm.nearness(it)));
        others.filter(|it| it.1 > 0.0)
    }

    /// How good the cluster around a firm is, from 0 to 1. The firm itself does not count.
    pub fn strength(&self, firm: &Place) -> f64 {
        if !can_cluster(firm.sector) {
            return 0.0;
        }
        // Most have far more than enough around them, and then the order does not matter.
        let rough: f64 = self.around(firm).map(|it| it.1).sum();
        if rough > ENOUGH + 0.001 {
            return 1.0;
        }
        let near = self.near(firm);
        clamp01(near.iter().fold(0.0, |sum, it| sum + it.1) / ENOUGH)
    }

    /// The strength for each firm that has any.
    pub fn strengths(&self) -> BTreeMap<FirmNumber, f64> {
        let all = self.squares.values().flatten();
        let strengths = all.map(|it| (it.number, self.strength(it)));
        strengths.filter(|it| it.1 > 0.0).collect()
    }
}

/// How good clusters are everywhere on the map, while one firm after another joins them.
#[derive(Clone, Debug)]
pub struct Field {
    trades: Trades,
    width: usize,
    height: usize,
    by_trade: BTreeMap<Sector, Sums>,
    /// How near a firm is to the cells around it, by row. It is in the middle.
    around: Arc<Vec<[f64; WIDE]>>,
}

/// Cells in a row that a firm is of use to.
const WIDE: usize = 2 * REACH as usize - 1;

/// How near all firms of a trade are to each cell, together.
#[derive(Clone, Debug)]
struct Sums {
    /// Not a number around firms that did not come in the order of their numbers, as the sum depends
    /// on that.
    cells: Vec<f64>,
    last: FirmNumber,
}

impl Field {
    pub fn of(trades: Trades, width: usize, height: usize) -> Self {
        let here = Place {
            number: FirmNumber::new(1),
            sector: Sector::Machinery,
            column: WIDE / 2,
            row: WIDE / 2,
        };
        let around = (0..WIDE).map(|row| {
            std::array::from_fn(|column| {
                here.nearness(&Place {
                    column,
                    row,
                    ..here
                })
            })
        });
        let mut field = Self {
            trades: Trades::default(),
            width,
            height,
            by_trade: BTreeMap::new(),
            around: Arc::new(around.collect()),
        };
        let mut all: Vec<_> = trades.squares.values().flatten().collect();
        all.sort_unstable_by_key(|it| it.number);
        for &place in all {
            field.count(&place);
        }
        field.trades = trades;
        field
    }

    pub fn add(&mut self, place: Place) {
        self.count(&place);
        self.trades.add(place);
    }

    fn count(&mut self, place: &Place) {
        if !can_cluster(place.sector) {
            return;
        }
        let sums = self.by_trade.entry(place.sector).or_insert_with(|| Sums {
            cells: vec![0.0; self.width * self.height],
            last: place.number,
        });
        let is_last = sums.last <= place.number;
        sums.last = sums.last.max(place.number);
        // The part of these cells that is on the map.
        let first = place.column.saturating_sub(WIDE / 2);
        let skipped = (WIDE / 2).saturating_sub(place.column);
        let last = self.width.min(place.column + WIDE / 2 + 1);
        for (rows, nearness) in self.around.iter().enumerate() {
            let row = (place.row + rows).checked_sub(WIDE / 2);
            let Some(row) = row.filter(|&row| row < self.height) else {
                continue;
            };
            let cells = &mut sums.cells[row * self.width..][first..last];
            for (sum, &nearness) in cells.iter_mut().zip(&nearness[skipped..]) {
                *sum += if is_last { nearness } else { f64::NAN };
            }
        }
    }

    /// How good the cluster is that a firm would join. See `Trades::strength`.
    pub fn strength(&self, firm: &Place) -> f64 {
        let Some(sums) = self.by_trade.get(&firm.sector) else {
            return 0.0;
        };
        let sum = sums.cells[firm.row * self.width + firm.column];
        if sum.is_nan() {
            return self.trades.strength(firm);
        }
        clamp01(sum / ENOUGH)
    }

    /// How good the cluster is around a firm that is in it.
    pub fn strength_for(&self, member: &Place) -> f64 {
        let sums = self.by_trade.get(&member.sector);
        let sum = sums.map_or(0.0, |it| it.cells[member.row * self.width + member.column]);
        // It counts itself there. Most have far more than enough others around them.
        if sum - 1.0 > ENOUGH + 0.001 {
            return 1.0;
        }
        self.trades.strength(member)
    }
}

fn square_of(place: &Place) -> [usize; 2] {
    [place.column, place.row].map(|it| it / REACH as usize)
}

/// How much more a firm makes there, from 1.
pub fn boost(strength: f64) -> f64 {
    1.0 + GAIN * strength
}

/// Firms of one trade, each of which has another one in reach.
#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    pub sector: Sector,
    /// In the order of their numbers.
    pub firms: Vec<FirmNumber>,
    /// Of its firms on average.
    pub strength: f64,
}

/// A campus cluster requires at least two staffed firms of the selected trade within
/// the college's reach and one another's reach. Firm cells are unique. Count each firm's
/// staffed jobs only once even if it belongs to several nearby pairs.
pub(crate) fn college_cluster(
    campus: usize,
    width: usize,
    staffed: impl Iterator<Item = (usize, u32)>,
) -> Option<(usize, u64, u64)> {
    let close = |a: usize, b: usize| {
        let dx = (a % width).abs_diff(b % width) as f64;
        let dy = (a / width).abs_diff(b / width) as f64;
        dx * dx + dy * dy < REACH * REACH
    };
    let mut total = 0;
    let mut near = Vec::new();
    for (cell, jobs) in staffed.filter(|&(_, jobs)| jobs > 0) {
        total += u64::from(jobs);
        if close(campus, cell) {
            near.push((cell, jobs));
        }
    }
    let members = near.iter().filter(|&&(cell, _)| {
        near.iter()
            .any(|&(other, _)| cell != other && close(cell, other))
    });
    let (firms, jobs) = members.fold((0, 0), |(count, jobs), &(_, filled)| {
        (count + 1, jobs + u64::from(filled))
    });
    (firms >= 2).then_some((firms, jobs, total))
}

/// The largest first.
pub fn clusters(trades: &Trades) -> Vec<Cluster> {
    let strengths = trades.strengths();
    let mut left: BTreeMap<FirmNumber, &Place> = trades
        .squares
        .values()
        .flatten()
        .filter(|it| strengths.contains_key(&it.number))
        .map(|it| (it.number, it))
        .collect();
    let mut clusters = Vec::new();
    while let Some((_, first)) = left.pop_first() {
        let mut found = vec![first];
        let mut next = 0;
        while let Some(&firm) = found.get(next) {
            let near = trades.near(firm);
            found.extend(near.iter().filter_map(|(it, _)| left.remove(&it.number)));
            next += 1;
        }
        let mut firms: Vec<_> = found.iter().map(|it| it.number).collect();
        firms.sort_unstable();
        let sum: f64 = firms.iter().map(|it| strengths[it]).sum();
        clusters.push(Cluster {
            sector: first.sector,
            strength: sum / firms.len() as f64,
            firms,
        });
    }
    clusters.sort_by(|a, b| {
        let by_size = b.firms.len().cmp(&a.firms.len());
        by_size.then_with(|| a.firms[0].cmp(&b.firms[0]))
    });
    clusters
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(number: u64, sector: Sector, column: usize) -> Place {
        Place {
            number: FirmNumber::new(number),
            sector,
            column,
            row: 0,
        }
    }

    fn row(sector: Sector, columns: &[usize]) -> Vec<Place> {
        let places = columns.iter().zip(1..);
        places.map(|(&it, number)| at(number, sector, it)).collect()
    }

    #[test]
    fn firms_of_one_trade_help_each_other_if_they_are_near() {
        let of = |columns: &[usize]| {
            Trades::of(row(Sector::Machinery, columns))
                .strengths()
                .remove(&FirmNumber::new(1))
        };
        assert_eq!(of(&[0]), None);
        assert_eq!(of(&[0, 10]), None);
        assert_eq!(of(&[0, 1]), Some(0.9 / ENOUGH));
        assert!(of(&[0, 1, 2]) > of(&[0, 1]));
        assert_eq!(of(&[0, 1, 1, 1, 1, 1]), Some(1.0));
        assert_eq!(boost(1.0), 1.0 + GAIN);
    }

    #[test]
    fn a_field_knows_the_strength_everywhere() {
        use prism_world::random::SeededRandom;

        let mut random = SeededRandom::new(3);
        let sectors = [Sector::Machinery, Sector::SteelMetals, Sector::Retail];
        for in_order in [true, false] {
            let mut roll = |below: usize| (random.next_f64() * below as f64) as usize;
            let mut places: Vec<_> = (1..=60)
                .map(|number| Place {
                    row: roll(18),
                    ..at(2 * number, sectors[roll(3)], roll(40))
                })
                .collect();
            if in_order {
                places.sort_by_key(|it| it.number);
            }
            let mut trades = Trades::of(places[..20].iter().copied());
            let mut field = Field::of(trades.clone(), 40, 18);
            for &place in &places[20..] {
                trades.add(place);
                field.add(place);
                for sector in sectors {
                    let there = Place {
                        row: roll(18),
                        ..at(1 + 2 * roll(60) as u64, sector, roll(40))
                    };
                    assert_eq!(field.strength(&there), trades.strength(&there));
                }
                // They do not count themselves.
                for member in trades.squares.values().flatten() {
                    assert_eq!(field.strength_for(member), trades.strength(member));
                }
            }
        }
    }

    #[test]
    fn others_and_shops_do_not_count() {
        let mixed = [
            at(1, Sector::Machinery, 0),
            at(2, Sector::SteelMetals, 1),
            at(3, Sector::Retail, 2),
            at(4, Sector::Retail, 3),
        ];
        let mixed = Trades::of(mixed);
        assert!(mixed.strengths().is_empty());
        assert!(clusters(&mixed).is_empty());
    }

    /// What `Trades::strength` must find, by looking at everyone.
    fn one_by_one(firm: &Place, others: &[Place]) -> f64 {
        let others = others.iter();
        let others = others.filter(|it| it.sector == firm.sector && it.number != firm.number);
        clamp01(others.map(|it| firm.nearness(it)).sum::<f64>() / ENOUGH)
    }

    #[test]
    fn near_firms_are_found_as_if_everyone_looked_at_all() {
        use prism_world::random::SeededRandom;

        let mut random = SeededRandom::new(4);
        let mut some = 0;
        for _ in 0..60 {
            let sectors = [Sector::Machinery, Sector::SteelMetals, Sector::Retail];
            let mut places: Vec<_> = (1..=60)
                .map(|number| Place {
                    row: random.next_below(50),
                    ..at(number, sectors[random.next_below(3)], random.next_below(50))
                })
                .collect();
            let trades = Trades::of(places.iter().copied());
            places.sort_by_key(|it| it.number);
            for place in &places {
                let expected = if can_cluster(place.sector) {
                    one_by_one(place, &places)
                } else {
                    0.0
                };
                assert_eq!(trades.strength(place), expected);
                some += usize::from(expected > 0.0 && expected < 1.0);
            }
        }
        assert!(some > 1_000, "{some}");
    }

    #[test]
    fn idn01_college_cluster_requires_two_staffed_in_reach_and_counts_each_firm_once() {
        let width = 100;
        let cell = |x, y| x + y * width;
        let campus = cell(20, 20);
        let mut staffed = [
            (cell(21, 21), 3),
            (cell(23, 20), 7),
            (cell(11, 20), 5),  // inside the campus radius, but no staffed partner
            (cell(12, 20), 0),  // does not supply a partner without staff
            (cell(30, 20), 20), // exactly outside the campus boundary
            (cell(40, 20), 9),  // distant jobs still count for the city's trade total
        ];
        let check = |firms: &[(usize, u32)]| college_cluster(campus, width, firms.iter().copied());
        assert_eq!(check(&staffed[..1]), None);
        assert_eq!(check(&staffed), Some((2, 10, 44)));
        staffed.reverse();
        assert_eq!(check(&staffed), Some((2, 10, 44)));
    }

    #[test]
    fn clusters_are_chains_of_near_firms() {
        // The first is too far from the third, but the second is near both.
        let mut places = row(Sector::Machinery, &[0, 7, 14, 40, 41, 80]);
        let found = clusters(&Trades::of(places.iter().copied()));
        let firms: Vec<Vec<_>> = found
            .iter()
            .map(|it| it.firms.iter().map(|it| it.get()).collect())
            .collect();
        assert_eq!(firms, [vec![1, 2, 3], vec![4, 5]]);
        // The order in which firms come does not matter.
        places.reverse();
        assert_eq!(clusters(&Trades::of(places.iter().copied())), found);
        // Without the one in the middle, the cluster is gone.
        places.retain(|it| it.number != FirmNumber::new(2));
        assert_eq!(clusters(&Trades::of(places.iter().copied())).len(), 1);
    }
}
