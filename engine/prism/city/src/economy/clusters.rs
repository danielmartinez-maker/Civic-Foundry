//! Firms of one trade that are near each other. They share suppliers and know-how, so they
//! make more, and others of their trade want to be there too.
//!
//! Nothing is kept: clusters follow from where firms are now.

use std::collections::BTreeMap;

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

/// How good the cluster around a firm is, from 0 to 1. The firm itself does not count.
pub fn strength<'a>(firm: &Place, others: impl Iterator<Item = &'a Place>) -> f64 {
    if !can_cluster(firm.sector) {
        return 0.0;
    }
    let others = others.filter(|it| it.sector == firm.sector && it.number != firm.number);
    clamp01(others.map(|it| firm.nearness(it)).sum::<f64>() / ENOUGH)
}

/// How much more a firm makes there, from 1.
pub fn boost(strength: f64) -> f64 {
    1.0 + GAIN * strength
}

/// The strength for each firm that has any.
pub fn strengths(places: &[Place]) -> BTreeMap<FirmNumber, f64> {
    let strengths = places
        .iter()
        .map(|it| (it.number, strength(it, places.iter())));
    strengths.filter(|it| it.1 > 0.0).collect()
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
pub fn clusters(places: &[Place]) -> Vec<Cluster> {
    let strengths = strengths(places);
    let mut left: Vec<&Place> = places
        .iter()
        .filter(|it| strengths.contains_key(&it.number))
        .collect();
    left.sort_by_key(|it| it.number);
    let mut clusters = Vec::new();
    while !left.is_empty() {
        let mut found = vec![left.remove(0)];
        let mut next = 0;
        while let Some(&firm) = found.get(next) {
            let is_near = |it: &&Place| it.sector == firm.sector && firm.nearness(it) > 0.0;
            let (near, far) = left.into_iter().partition::<Vec<_>, _>(is_near);
            found.extend(near);
            left = far;
            next += 1;
        }
        let mut firms: Vec<_> = found.iter().map(|it| it.number).collect();
        firms.sort_unstable();
        let sum: f64 = firms.iter().map(|it| strengths[it]).sum();
        clusters.push(Cluster {
            sector: found[0].sector,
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
            strengths(&row(Sector::Machinery, columns)).remove(&FirmNumber::new(1))
        };
        assert_eq!(of(&[0]), None);
        assert_eq!(of(&[0, 10]), None);
        assert_eq!(of(&[0, 1]), Some(0.9 / ENOUGH));
        assert!(of(&[0, 1, 2]) > of(&[0, 1]));
        assert_eq!(of(&[0, 1, 1, 1, 1, 1]), Some(1.0));
        assert_eq!(boost(1.0), 1.0 + GAIN);
    }

    #[test]
    fn others_and_shops_do_not_count() {
        let mixed = [
            at(1, Sector::Machinery, 0),
            at(2, Sector::SteelMetals, 1),
            at(3, Sector::Retail, 2),
            at(4, Sector::Retail, 3),
        ];
        assert!(strengths(&mixed).is_empty());
        assert!(clusters(&mixed).is_empty());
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
        let found = clusters(&places);
        let firms: Vec<Vec<_>> = found
            .iter()
            .map(|it| it.firms.iter().map(|it| it.get()).collect())
            .collect();
        assert_eq!(firms, [vec![1, 2, 3], vec![4, 5]]);
        // The order in which firms come does not matter.
        places.reverse();
        assert_eq!(clusters(&places), found);
        // Without the one in the middle, the cluster is gone.
        places.retain(|it| it.number != FirmNumber::new(2));
        assert_eq!(clusters(&places).len(), 1);
    }
}
