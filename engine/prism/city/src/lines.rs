//! Power lines and pipes along the streets. They have room for so much, and power lines lose
//! some on the way.

use std::sync::Arc;

use crate::flow::Flow;
use crate::road_groups::RoadGroups;
use crate::roads::{RoadKind, Roads};

/// Amounts are counted in hundredths, so that none appear or get lost.
const PARTS: f64 = 100.0;
/// The share that a full line loses in each cell. One that carries less loses a smaller share.
const LOSS: f64 = 0.002;

/// What a line along a street carries at most.
pub const fn line_capacity(kind: RoadKind) -> f64 {
    match kind {
        RoadKind::Local => 360.0,
        RoadKind::Collector => 900.0,
        RoadKind::Arterial => 2_400.0,
    }
}

/// What the water pipes along a street carry at most in a pass. Sewers are as wide.
pub const fn pipe_capacity(kind: RoadKind) -> u64 {
    match kind {
        RoadKind::Local => 300,
        RoadKind::Collector => 750,
        RoadKind::Arterial => 2_000,
    }
}

/// A kind of lines along streets.
#[derive(Clone, Copy)]
pub struct Lines<'a> {
    pub roads: &'a Roads,
    pub groups: &'a RoadGroups,
    pub capacity: fn(RoadKind) -> f64,
}

impl<'a> Lines<'a> {
    pub fn power((roads, groups): (&'a Roads, &'a RoadGroups)) -> Self {
        Self {
            roads,
            groups,
            capacity: line_capacity,
        }
    }

    pub fn pipes((roads, groups): (&'a Roads, &'a RoadGroups)) -> Self {
        Self {
            roads,
            groups,
            capacity: |kind| pipe_capacity(kind) as f64,
        }
    }
}

/// Where a station puts power into the lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Feed {
    pub cell: usize,
    /// The group of streets.
    pub group: usize,
    pub units: f64,
}

/// What a building takes from the lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    pub cell: usize,
    /// The group of streets. `None` if it is beside none.
    pub group: Option<usize>,
    pub units: f64,
    /// Those with a lower rank go first where a line is full.
    pub rank: usize,
}

#[derive(Clone, Debug)]
pub struct Carried {
    /// The share that arrives at each load, from 0 to 1.
    pub shares: Vec<f64>,
    /// How full the fullest line at each street cell is, from 0 to 1, by cell. Only where
    /// something flows.
    pub used: Vec<(usize, f64)>,
    /// What lines lose in each group of streets.
    pub lost: Vec<f64>,
}

/// What flowed through the pipes of a city last. Water flows the same way again while streets,
/// plants and buildings stay the same, and to find that way takes long.
#[derive(Clone, Debug, Default)]
pub struct LastFlow(Option<Arc<Flowed>>);

#[derive(Debug)]
struct Flowed {
    /// The revision of the streets.
    streets: u64,
    feeds: Vec<Feed>,
    loads: Vec<Load>,
    carried: Carried,
}

impl LastFlow {
    /// As `carry` for the pipes of the city that this belongs to.
    pub fn carry(
        &mut self,
        streets: (&Roads, &RoadGroups),
        feeds: Vec<Feed>,
        loads: &[Load],
    ) -> Carried {
        let revision = streets.0.revision();
        let is_same =
            |it: &&Arc<Flowed>| it.streets == revision && it.feeds == feeds && it.loads == loads;
        if let Some(last) = self.0.as_ref().filter(is_same) {
            return last.carried.clone();
        }
        let carried = carry(Lines::pipes(streets), &feeds, loads);
        self.0 = Some(Arc::new(Flowed {
            streets: revision,
            feeds,
            loads: loads.to_vec(),
            carried: carried.clone(),
        }));
        carried
    }
}

fn parts(units: f64) -> u64 {
    (units * PARTS).round() as u64
}

/// Lets power flow from stations to buildings, by the ways that serve the most of them.
pub fn carry(lines: Lines, feeds: &[Feed], loads: &[Load]) -> Carried {
    let Lines { roads, groups, .. } = lines;
    let line_capacity = lines.capacity;
    let grid = groups.grid();
    let mut flow = Flow::default();
    let (source, sink) = (flow.add_node(), flow.add_node());
    let kind = |cell: usize| roads.cells()[cell];
    // Streets away from any station carry nothing.
    let mut is_fed = vec![false; groups.count()];
    for feed in feeds.iter().filter(|it| it.units > 0.0) {
        is_fed[feed.group] = true;
    }
    let nodes: Vec<_> = (0..grid.len())
        .map(|cell| {
            let group = groups.at(cell)?;
            is_fed[group].then(|| flow.add_node())
        })
        .collect();
    let mut links = Vec::new();
    for (cell, node) in nodes.iter().enumerate() {
        let (Some(node), Some(here)) = (*node, kind(cell)) else {
            continue;
        };
        for next in grid.sides(cell).filter(|&next| next > cell) {
            let (Some(other), Some(there)) = (nodes[next], kind(next)) else {
                continue;
            };
            let capacity = f64::min(line_capacity(here), line_capacity(there));
            let line = flow.connect_both_ways(node, other, parts(capacity));
            links.push((line, [cell, next], capacity));
        }
    }
    let beside = |cell: usize, group: usize| {
        let sides = grid.sides(cell);
        let sides = sides.filter(move |&side| groups.at(side) == Some(group));
        sides.filter_map(|side| nodes[side]).collect::<Vec<_>>()
    };
    // Loads that are not whole are rounded, so stations may give a little more than they have.
    let slack = loads.iter().filter(|it| it.units.fract() != 0.0).count() as u64;
    for feed in feeds.iter().filter(|it| it.units > 0.0) {
        let station = flow.add_node();
        let units = parts(feed.units) + slack;
        flow.connect(source, station, units);
        for street in beside(feed.cell, feed.group) {
            flow.connect(station, street, units);
        }
    }
    let taken: Vec<_> = loads
        .iter()
        .map(|load| {
            let group = load.group.filter(|&group| is_fed[group])?;
            let units = parts(load.units);
            if units == 0 {
                return None;
            }
            let building = flow.add_node();
            for street in beside(load.cell, group) {
                flow.connect(street, building, units);
            }
            Some((flow.connect(building, sink, 0), units))
        })
        .collect();
    // Who was served stays served, whoever comes later.
    let last = loads.iter().map(|load| load.rank).max().unwrap_or(0);
    for rank in 0..=last {
        for (load, taken) in loads.iter().zip(&taken) {
            if let Some((pipe, units)) = *taken
                && load.rank == rank
            {
                flow.widen(pipe, units);
            }
        }
        flow.fill(source, sink);
    }

    let mut lost = vec![0.0; groups.count()];
    let mut used = vec![0.0; grid.len()];
    for (line, ends, capacity) in links {
        let carried = flow.carried(line) as f64 / PARTS;
        let share = f64::min(1.0, carried / capacity);
        for cell in ends {
            used[cell] = f64::max(used[cell], share);
        }
        if let Some(group) = groups.at(ends[0]) {
            lost[group] += carried * share * LOSS;
        }
    }
    let shares = loads.iter().zip(taken).map(|(load, taken)| match taken {
        Some((pipe, units)) => flow.used(pipe) as f64 / units as f64,
        None if load.units <= 0.0 || load.group.is_some_and(|group| is_fed[group]) => 1.0,
        None => 0.0,
    });
    Carried {
        shares: shares.collect(),
        used: used
            .into_iter()
            .enumerate()
            .filter(|it| it.1 > 0.0)
            .collect(),
        lost,
    }
}

#[cfg(test)]
mod tests {
    use prism_world::drainage::Grid;

    use super::*;

    /// One street from west to east in the middle of three rows.
    fn street(width: usize, kind: RoadKind) -> (Roads, RoadGroups) {
        let grid = Grid { width, height: 3 };
        let cells = (0..grid.len()).map(|cell| (cell / width == 1).then_some(kind));
        let roads = Roads::from_cells(cells.collect());
        let groups = RoadGroups::build(&roads, grid);
        (roads, groups)
    }

    fn load(cell: usize, units: f64, rank: usize) -> Load {
        Load {
            cell,
            group: Some(0),
            units,
            rank,
        }
    }

    fn feed(units: f64) -> Feed {
        Feed {
            cell: 0,
            group: 0,
            units,
        }
    }

    #[test]
    fn a_building_beyond_the_capacity_of_a_line_loses_supply() {
        let (roads, groups) = street(12, RoadKind::Local);
        let loads: Vec<_> = (2..12).map(|cell| load(cell, 45.0, 0)).collect();
        let carried = carry(Lines::power((&roads, &groups)), &[feed(1_000.0)], &loads);
        let arrived: f64 = carried.shares.iter().sum::<f64>() * 45.0;
        assert!((arrived - line_capacity(RoadKind::Local)).abs() < 0.2);
        assert!(carried.used.iter().any(|it| it.1 >= 1.0));
        // A wider street carries it all.
        let (roads, groups) = street(12, RoadKind::Collector);
        let carried = carry(Lines::power((&roads, &groups)), &[feed(1_000.0)], &loads);
        assert!(carried.shares.iter().all(|&it| it == 1.0));
        assert!(carried.lost[0] > 0.0);
    }

    #[test]
    fn those_who_matter_most_keep_power_when_a_line_is_full() {
        let (roads, groups) = street(12, RoadKind::Local);
        // The one at the end is the most important.
        let mut loads: Vec<_> = (2..12).map(|cell| load(cell, 60.0, 1)).collect();
        loads.push(load(35, 60.0, 0));
        let carried = carry(Lines::power((&roads, &groups)), &[feed(1_000.0)], &loads);
        assert_eq!(carried.shares[10], 1.0);
        assert!(carried.shares[..10].iter().any(|&it| it < 1.0));
    }

    #[test]
    fn a_second_way_or_a_nearer_station_helps() {
        let (roads, groups) = street(12, RoadKind::Local);
        let loads: Vec<_> = (2..12).map(|cell| load(cell, 45.0, 0)).collect();
        let far = Feed {
            cell: 35,
            group: 0,
            units: 500.0,
        };
        let carried = carry(Lines::power((&roads, &groups)), &[feed(500.0), far], &loads);
        assert!(carried.shares.iter().all(|&it| it == 1.0));
    }

    #[test]
    fn what_flowed_last_only_counts_while_all_is_the_same() {
        let (roads, groups) = street(12, RoadKind::Local);
        let mut last = LastFlow::default();
        let mut same = |roads: &Roads, units, loads: &[Load]| {
            for _ in 0..2 {
                let known = last.carry((roads, &groups), vec![feed(units)], loads);
                let new = carry(Lines::pipes((roads, &groups)), &[feed(units)], loads);
                assert_eq!(known.shares, new.shares);
                assert_eq!(known.used, new.used);
                assert_eq!(known.lost, new.lost);
            }
            last.0.as_ref().map(Arc::as_ptr)
        };
        let mut loads: Vec<_> = (2..12).map(|cell| load(cell, 60.0, 0)).collect();
        let first = same(&roads, 1_000.0, &loads);
        assert_eq!(same(&roads, 1_000.0, &loads), first);
        assert_ne!(same(&roads, 200.0, &loads), first);
        loads[3].units = 10.0;
        same(&roads, 200.0, &loads);
        // Wider streets have wider pipes.
        same(&roads, 1_000.0, &loads);
        let wide = street(12, RoadKind::Arterial).0;
        let roads = roads.changed_to(wide.cells().to_vec());
        same(&roads, 1_000.0, &loads);
    }

    #[test]
    fn nothing_flows_without_a_station() {
        let (roads, groups) = street(6, RoadKind::Local);
        let away = Load {
            group: None,
            ..load(17, 5.0, 0)
        };
        let carried = carry(
            Lines::power((&roads, &groups)),
            &[],
            &[load(2, 5.0, 0), away],
        );
        assert_eq!(carried.shares, [0.0, 0.0]);
        assert!(carried.used.is_empty());
    }
}
