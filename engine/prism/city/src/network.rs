//! The street network that road cells make, from `src/simulation/transportation/`.
//!
//! Every road cell is a junction. Two neighbors are joined by a carriageway each
//! way, and a turn leads from one carriageway to the next. The game names all of
//! these with text and settles ties by comparing names. Here they are numbers
//! that sort the same way, so names are only made for saves.

use crate::Invalid;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use prism_world::drainage::Grid;

use crate::economy::names::Place;
use crate::roads::{RoadKind, Roads};

/// Kinds of traffic, as bits. Codes are shared with the game.
pub const PRIVATE_CAR: u32 = 1;
pub const BICYCLE: u32 = 1 << 6;
pub const ALL_TRAFFIC: u32 = 0b111_1111;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Junction {
    pub cell: usize,
    pub kind: RoadKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carriageway {
    pub from: usize,
    pub to: usize,
}

/// Codes are shared with `scripts/prism/`. Nobody turns back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum TurnKind {
    Through = 0,
    Right = 1,
    Left = 2,
}

impl TurnKind {
    pub fn penalty_ticks(self) -> f64 {
        match self {
            Self::Through => 0.0,
            Self::Right => 1.0,
            Self::Left => 2.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    pub from: usize,
    pub to: usize,
    pub kind: TurnKind,
    pub closed_to_private_cars: bool,
}

impl Turn {
    /// The traffic that may make this turn.
    pub fn permissions(&self) -> u32 {
        if self.closed_to_private_cars {
            ALL_TRAFFIC & !PRIVATE_CAR
        } else {
            ALL_TRAFFIC
        }
    }
}

/// The cells a turn comes from, passes and goes to.
pub type TurnCells = [usize; 3];

/// All lists are in the order of the game's names.
#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    width: usize,
    junctions: Vec<Junction>,
    /// One per map cell.
    junction_at: Vec<Option<usize>>,
    /// Both directions of a street are next to each other.
    carriageways: Vec<Carriageway>,
    /// For each junction, the carriageways that arrive and leave.
    arriving: Vec<Vec<usize>>,
    leaving: Vec<Vec<usize>>,
    /// All carriageways, by the junction where they end.
    by_arrival: Vec<u32>,
    /// The position of each carriageway in `by_arrival`.
    arrival_number: Vec<u32>,
    /// How many carriageways end at a junction before each.
    arrivals_before: Vec<u32>,
    /// All carriageways, by where they begin and then where they end.
    ways_by_ends: Vec<usize>,
    turns: Vec<Turn>,
    /// The turns at the end of each carriageway.
    turns_after: Vec<Range<usize>>,
}

impl Network {
    pub fn build(roads: &Roads, width: usize) -> Self {
        let mut junctions: Vec<_> = roads
            .cells()
            .iter()
            .enumerate()
            .filter_map(|(cell, kind)| kind.map(|kind| Junction { cell, kind }))
            .collect();
        junctions.sort_by_key(|junction| Place::of(junction.cell, width));

        let mut junction_at = vec![None; roads.cells().len()];
        for (index, junction) in junctions.iter().enumerate() {
            junction_at[junction.cell] = Some(index);
        }

        let grid = Grid {
            width,
            height: junction_at.len() / width,
        };
        let mut carriageways = Vec::new();
        for (index, junction) in junctions.iter().enumerate() {
            let mut later: Vec<_> = grid
                .sides(junction.cell)
                .filter_map(|cell| junction_at[cell])
                .filter(|&other| other > index)
                .collect();
            later.sort_unstable();
            for other in later {
                let [from, to] = [index, other];
                carriageways.push(Carriageway { from, to });
                carriageways.push(Carriageway { from: to, to: from });
            }
        }

        let mut arriving = vec![Vec::new(); junctions.len()];
        let mut leaving = vec![Vec::new(); junctions.len()];
        for (index, way) in carriageways.iter().enumerate() {
            arriving[way.to].push(index);
            leaving[way.from].push(index);
        }

        let by_arrival: Vec<_> = arriving.iter().flatten().map(|&way| way as u32).collect();
        let mut arrival_number = vec![0; carriageways.len()];
        for (number, &way) in by_arrival.iter().enumerate() {
            arrival_number[way as usize] = number as u32;
        }
        let mut arrivals = 0;
        let arrivals_before = arriving.iter().map(|ways| {
            let before = arrivals;
            arrivals += ways.len() as u32;
            before
        });
        let arrivals_before = arrivals_before.collect();

        let mut ways_by_ends: Vec<_> = (0..carriageways.len()).collect();
        ways_by_ends.sort_unstable_by_key(|&way: &usize| {
            let Carriageway { from, to } = carriageways[way];
            (from, to)
        });

        let mut network = Self {
            width,
            junctions,
            junction_at,
            turns: Vec::new(),
            turns_after: vec![0..0; carriageways.len()],
            carriageways,
            arriving,
            leaving,
            by_arrival,
            arrival_number,
            arrivals_before,
            ways_by_ends,
        };
        network.add_turns();
        network
    }

    fn add_turns(&mut self) {
        let mut turns = Vec::new();
        for (arriving, leaving) in self.arriving.iter().zip(&self.leaving) {
            for &from in arriving {
                let first = turns.len();
                turns.extend(leaving.iter().filter_map(|&to| self.turn(from, to)));
                self.turns_after[from] = first..turns.len();
            }
        }
        self.turns = turns;
    }

    /// `None` if it leads back the way it came.
    fn turn(&self, from: usize, to: usize) -> Option<Turn> {
        let [before, after] = [self.heading(from), self.heading(to)];
        // South is down, so a positive turn is clockwise.
        let kind = match before.0 * after.1 - before.1 * after.0 {
            1 => TurnKind::Right,
            -1 => TurnKind::Left,
            _ if before == after => TurnKind::Through,
            _ => return None,
        };
        Some(Turn {
            from,
            to,
            kind,
            closed_to_private_cars: false,
        })
    }

    /// Steps east and south from one end of a carriageway to the other.
    pub fn heading(&self, way: usize) -> (i64, i64) {
        let way = self.carriageways[way];
        let [from, to] = [way.from, way.to].map(|junction| self.position(junction));
        (to.0 as i64 - from.0 as i64, to.1 as i64 - from.1 as i64)
    }

    /// Rebuilds for changed roads. Turns that are still there stay banned.
    pub fn rebuild(&mut self, roads: &Roads) {
        *self = self.rebuilt(roads);
    }

    pub(crate) fn rebuilt(&self, roads: &Roads) -> Self {
        let banned: HashSet<TurnCells> = self
            .turns
            .iter()
            .filter(|turn| turn.closed_to_private_cars)
            .map(|turn| self.turn_cells(turn))
            .collect();
        let mut next = Self::build(roads, self.width);
        if !banned.is_empty() {
            for index in 0..next.turns.len() {
                let cells = next.turn_cells(&next.turns[index]);
                next.turns[index].closed_to_private_cars = banned.contains(&cells);
            }
        }
        next
    }

    pub fn turn_cells(&self, turn: &Turn) -> TurnCells {
        let [from, to] = [turn.from, turn.to].map(|way| self.carriageways[way]);
        [from.from, from.to, to.to].map(|junction| self.junctions[junction].cell)
    }

    /// The turn that comes from, passes and goes to these cells.
    pub fn turn_through(&self, cells: TurnCells) -> Option<&Turn> {
        let [from, at, to] = cells;
        let from = self.way_through([from, at])?;
        let to = self.way_through([at, to])?;
        let mut turns = self.turns_after(from).iter();
        turns.find(|turn| turn.to == to)
    }

    /// The carriageway from one cell to the next.
    pub fn way_through(&self, cells: [usize; 2]) -> Option<usize> {
        let [from, to] = cells.map(|cell| self.junction_at.get(cell).copied().flatten());
        self.way_between([from?, to?])
    }

    /// The carriageway from one junction to the next.
    pub(crate) fn way_between(&self, junctions: [usize; 2]) -> Option<usize> {
        let [from, to] = junctions;
        let mut leaving = self.leaving[from].iter().copied();
        leaving.find(|&way| self.carriageways[way].to == to)
    }

    /// The cells of a carriageway that a save calls an edge.
    pub fn edge_cells(&self, name: &str) -> Option<[usize; 2]> {
        let (from, to) = name.strip_prefix("e:")?.split_once('>')?;
        let cells = [self.node_cell(from)?, self.node_cell(to)?];
        self.way_through(cells).map(|_| cells)
    }

    /// The cell of a junction that a save calls a node.
    pub(crate) fn node_cell(&self, name: &str) -> Option<usize> {
        let (x, y) = name.strip_prefix("n:")?.split_once(',')?;
        let (x, y): (usize, usize) = (x.parse().ok()?, y.parse().ok()?);
        let cell = y.checked_mul(self.width)?.checked_add(x)?;
        let is_there = cell < self.junction_at.len() && self.node_name(cell) == name;
        is_there.then_some(cell)
    }

    /// Another name for a junction, which vehicles in saves use.
    pub fn node_name(&self, cell: usize) -> String {
        format!("n:{},{}", cell % self.width, cell / self.width)
    }

    /// Another name for a carriageway, which vehicles in saves use.
    pub fn edge_name(&self, cells: [usize; 2]) -> String {
        let [from, to] = cells.map(|cell| self.node_name(cell));
        format!("e:{from}>{to}")
    }

    pub(crate) fn edge_names(&self, cells: &[usize]) -> Vec<String> {
        let edges = cells.windows(2);
        edges
            .map(|cells| self.edge_name([cells[0], cells[1]]))
            .collect()
    }

    /// The cells along edges. `None` if they do not follow each other, or turn back.
    pub(crate) fn route_cells(&self, edges: &[String]) -> Option<Vec<usize>> {
        let mut cells = Vec::with_capacity(edges.len() + 1);
        for name in edges {
            let [from, to] = self.edge_cells(name)?;
            if cells.last().is_some_and(|&last| last != from) {
                return None;
            }
            if cells.is_empty() {
                cells.push(from);
            }
            cells.push(to);
        }
        (!turns_back(&cells)).then_some(cells)
    }

    /// A carriageway of the street that a save calls a segment, if it is there.
    pub(crate) fn segment_way(&self, name: &str) -> Option<usize> {
        let (from, to) = name.strip_prefix("s:legacy:")?.split_once('>')?;
        let way = self.way_through(self.edge_cells(&format!("e:n:{from}>n:{to}"))?)?;
        (self.segment_name(way) == name).then_some(way)
    }

    /// Whether a lane is there.
    pub(crate) fn has_lane(&self, name: &str) -> bool {
        let find = || {
            let (way, _) = name.strip_prefix("l:c:")?.rsplit_once(':')?;
            let (_, junctions) = way.split_once(":j:legacy:")?;
            let (from, to) = junctions.split_once(">j:legacy:")?;
            self.way_through(self.edge_cells(&format!("e:n:{from}>n:{to}"))?)
        };
        find().is_some_and(|way| self.lane_names(way).any(|lane| lane == name))
    }

    /// The name of the street that a carriageway belongs to.
    pub(crate) fn segment_name(&self, way: usize) -> String {
        let Carriageway { from, to } = self.carriageways[way];
        let [a, b] = [from.min(to), from.max(to)].map(|junction| self.position(junction));
        format!("s:legacy:{},{}>{},{}", a.0, a.1, b.0, b.1)
    }

    /// The names of the lanes of a carriageway, from the first.
    pub(crate) fn lane_names(&self, way: usize) -> impl Iterator<Item = String> {
        let name = self.carriageway_name(way);
        (0..self.road_kind(way).lanes()).map(move |lane| format!("l:{name}:{lane}"))
    }

    /// The cells at the ends of a carriageway.
    pub fn ends_of(&self, way: usize) -> [usize; 2] {
        let Carriageway { from, to } = self.carriageways[way];
        [from, to].map(|junction| self.junctions[junction].cell)
    }

    /// The carriageway back.
    pub(crate) fn opposite(&self, way: usize) -> usize {
        way ^ 1
    }

    /// Bans the left turns that a save names.
    pub fn restore_bans(&mut self, names: &[String]) -> Result<(), Invalid> {
        if names.is_empty() {
            return Ok(());
        }
        let lefts: HashMap<String, usize> = self
            .turns
            .iter()
            .enumerate()
            .filter(|(_, turn)| turn.kind == TurnKind::Left)
            .map(|(index, turn)| (self.turn_name(turn), index))
            .collect();
        for name in names {
            let turn = &mut self.turns[*lefts.get(name).ok_or(Invalid("turn bans"))?];
            if std::mem::replace(&mut turn.closed_to_private_cars, true) {
                return Err(Invalid("turn bans"));
            }
        }
        Ok(())
    }

    /// Bans private cars from a turn, or lets them back. Returns false if it is
    /// not a left turn.
    pub fn set_ban(&mut self, turn: usize, banned: bool) -> bool {
        match self.turns.get_mut(turn) {
            Some(turn) if turn.kind == TurnKind::Left => {
                turn.closed_to_private_cars = banned;
                true
            }
            _ => false,
        }
    }

    /// Restore the separate format-2 through-turn list. Validate every name before applying.
    pub fn restore_through_bans(&mut self, names: &[String]) -> Result<(), Invalid> {
        if names.is_empty() {
            return Ok(());
        }
        let through: HashMap<String, usize> = self
            .turns
            .iter()
            .enumerate()
            .filter(|(_, turn)| turn.kind == TurnKind::Through)
            .map(|(index, turn)| (self.turn_name(turn), index))
            .collect();
        let mut chosen = HashSet::new();
        let mut indices = Vec::with_capacity(names.len());
        for name in names {
            let index = *through.get(name).ok_or(Invalid("through turn bans"))?;
            if self.turns[index].closed_to_private_cars || !chosen.insert(index) {
                return Err(Invalid("through turn bans"));
            }
            indices.push(index);
        }
        for index in indices {
            self.turns[index].closed_to_private_cars = true;
        }
        Ok(())
    }

    /// Only through movements are handled here; left-turn policy remains separate.
    pub fn set_through_ban(&mut self, turn: usize, banned: bool) -> bool {
        match self.turns.get_mut(turn) {
            Some(turn) if turn.kind == TurnKind::Through => {
                turn.closed_to_private_cars = banned;
                true
            }
            _ => false,
        }
    }

    pub(crate) fn through_bans(&self) -> Vec<String> {
        self.bans_of_kind(TurnKind::Through)
    }

    /// The game's name for a turn, which saves use.
    pub fn turn_name(&self, turn: &Turn) -> String {
        let junction = self.junction_name(self.carriageways[turn.from].to);
        let [from, to] = [turn.from, turn.to].map(|way| self.carriageway_name(way));
        format!("m:{junction}:{from}>{to}")
    }

    fn carriageway_name(&self, way: usize) -> String {
        self.name_between(self.ends_of(way))
    }

    /// The name of the carriageway between two cells, which need not be there any more.
    pub(crate) fn name_between(&self, ends: [usize; 2]) -> String {
        let name = |cell: usize| format!("{},{}", cell % self.width, cell / self.width);
        let [from, to] = ends.map(name);
        let mut segment = ends;
        segment.sort_by_key(|&cell| Place::of(cell, self.width));
        let [a, b] = segment.map(name);
        format!("c:s:legacy:{a}>{b}:j:legacy:{from}>j:legacy:{to}")
    }

    /// The names of left turns that private cars must not make, in their order.
    pub(crate) fn bans(&self) -> Vec<String> {
        self.bans_of_kind(TurnKind::Left)
    }

    fn bans_of_kind(&self, kind: TurnKind) -> Vec<String> {
        let banned = self
            .turns
            .iter()
            .filter(|turn| turn.kind == kind && turn.closed_to_private_cars);
        let mut names: Vec<_> = banned.map(|turn| self.turn_name(turn)).collect();
        names.sort();
        names
    }

    /// The cells of all junctions, by the names that saves use.
    pub fn cells_by_name(&self) -> HashMap<String, usize> {
        let junctions = self.junctions.iter().enumerate();
        junctions
            .map(|(index, junction)| (self.junction_name(index), junction.cell))
            .collect()
    }

    /// All turns, by the names that saves use.
    pub fn turns_by_name(&self) -> HashMap<String, TurnCells> {
        let turns = self.turns.iter();
        turns
            .map(|turn| (self.turn_name(turn), self.turn_cells(turn)))
            .collect()
    }

    /// The game's name for a junction, which saves use.
    pub fn junction_name(&self, junction: usize) -> String {
        let (x, y) = self.position(junction);
        format!("j:legacy:{x},{y}")
    }

    /// Column and row on the map.
    pub fn position(&self, junction: usize) -> (usize, usize) {
        let cell = self.junctions[junction].cell;
        (cell % self.width, cell / self.width)
    }

    pub fn junctions(&self) -> &[Junction] {
        &self.junctions
    }

    pub fn junction_at(&self, cell: usize) -> Option<usize> {
        self.junction_at[cell]
    }

    pub fn carriageways(&self) -> &[Carriageway] {
        &self.carriageways
    }

    /// All carriageways in the order of their other names, those of edges.
    pub fn ways_by_ends(&self) -> &[usize] {
        &self.ways_by_ends
    }

    pub fn arriving(&self, junction: usize) -> &[usize] {
        &self.arriving[junction]
    }

    /// The carriageway with a number, when they are counted by the junction where they end.
    pub(crate) fn arrival(&self, number: usize) -> usize {
        self.by_arrival[number] as usize
    }

    pub(crate) fn arrival_number(&self, way: usize) -> usize {
        self.arrival_number[way] as usize
    }

    pub(crate) fn arrivals_before(&self, junction: usize) -> usize {
        self.arrivals_before[junction] as usize
    }

    pub fn leaving(&self, junction: usize) -> &[usize] {
        &self.leaving[junction]
    }

    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    pub fn turns_after(&self, way: usize) -> &[Turn] {
        &self.turns[self.turns_after[way].clone()]
    }

    /// The positions of the turns after a carriageway.
    pub(crate) fn turn_numbers_after(&self, way: usize) -> Range<usize> {
        self.turns_after[way].clone()
    }

    /// The position of the turn from one carriageway into another.
    pub(crate) fn turn_between(&self, from: usize, to: usize) -> Option<usize> {
        let mut turns = self.turn_numbers_after(from);
        turns.find(|&turn| self.turns[turn].to == to)
    }

    /// Whether a carriageway runs east or west.
    pub fn is_horizontal(&self, way: usize) -> bool {
        self.heading(way).0 != 0
    }

    /// The kind of road a carriageway runs on: that of the cell it leaves.
    pub fn road_kind(&self, way: usize) -> RoadKind {
        self.junctions[self.carriageways[way].from].kind
    }
}

/// Names hold a cell as `x,y`, and text puts 10 before 2.
pub(crate) fn turns_back(cells: &[usize]) -> bool {
    cells.windows(3).any(|cells| cells[0] == cells[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A crossing of two streets, with rows as `y`.
    fn crossing() -> Network {
        let mut cells = vec![None; 9];
        for cell in [1, 3, 4, 5, 7] {
            cells[cell] = Some(RoadKind::Local);
        }
        Network::build(&Roads::from_cells(cells), 3)
    }

    fn turn_between(network: &Network, cells: TurnCells) -> usize {
        network
            .turns()
            .iter()
            .position(|turn| network.turn_cells(turn) == cells)
            .unwrap()
    }

    #[test]
    fn a_crossing_has_every_turn_but_the_way_back() {
        let network = crossing();
        assert_eq!(network.carriageways().len(), 8);
        assert_eq!(network.turns().len(), 12);
        let kind = |cells| network.turns()[turn_between(&network, cells)].kind;
        // Arriving from the west: north is left, south is right.
        assert_eq!(kind([3, 4, 1]), TurnKind::Left);
        assert_eq!(kind([3, 4, 5]), TurnKind::Through);
        assert_eq!(kind([3, 4, 7]), TurnKind::Right);
    }

    #[test]
    fn a_street_has_two_ends_on_the_map() {
        let network = crossing();
        assert!(network.way_through([4, 5]).is_some());
        assert_eq!(network.way_through([4, 0]), None);
        assert_eq!(network.way_through([7, 10]), None);
    }

    #[test]
    fn names_are_those_that_saves_use() {
        let network = crossing();
        let turn = network.turns()[turn_between(&network, [3, 4, 1])];
        assert_eq!(
            network.turn_name(&turn),
            "m:j:legacy:1,1:c:s:legacy:0,1>1,1:j:legacy:0,1>j:legacy:1,1>c:s:legacy:1,0>1,1:j:legacy:1,1>j:legacy:1,0"
        );
    }

    #[test]
    fn through_bans_are_directional_and_separate_from_left_bans() {
        let mut network = crossing();
        let through = turn_between(&network, [3, 4, 5]);
        let reverse = turn_between(&network, [5, 4, 3]);
        let left = turn_between(&network, [3, 4, 1]);
        assert!(!network.set_through_ban(left, true));
        assert!(network.set_through_ban(through, true));
        assert!(network.turns()[through].closed_to_private_cars);
        assert!(!network.turns()[reverse].closed_to_private_cars);
        let name = network.turn_name(&network.turns()[through]);
        assert_eq!(network.through_bans(), vec![name.clone()]);
        assert!(network.bans().is_empty());
        let mut restored = crossing();
        assert_eq!(
            restored.restore_bans(std::slice::from_ref(&name)),
            Err(Invalid("turn bans"))
        );
        let mut restored = crossing();
        assert_eq!(
            restored.restore_through_bans(std::slice::from_ref(&name)),
            Ok(())
        );
        assert_eq!(restored.through_bans(), vec![name.clone()]);
        let mut invalid = crossing();
        assert!(invalid.restore_through_bans(&[name.clone(), name]).is_err());
        let mut cells = vec![None; 9];
        for cell in [1, 3, 4, 5, 7] {
            cells[cell] = Some(RoadKind::Local);
        }
        network.rebuild(&Roads::from_cells(cells.clone()));
        assert_eq!(network.through_bans().len(), 1);
        cells[5] = None;
        network.rebuild(&Roads::from_cells(cells));
        assert!(network.through_bans().is_empty());
    }

    #[test]
    fn a_ban_lasts_as_long_as_its_streets() {
        let mut network = crossing();
        let turn = turn_between(&network, [3, 4, 1]);
        assert!(network.set_ban(turn, true));
        assert!(!network.set_ban(turn_between(&network, [3, 4, 5]), true));
        let name = network.turn_name(&network.turns()[turn]);
        let bans = |network: &Network| {
            let banned = |turn: &&Turn| turn.closed_to_private_cars;
            network.turns().iter().filter(banned).count()
        };

        let mut cells = vec![None; 9];
        for cell in [1, 3, 4] {
            cells[cell] = Some(RoadKind::Local);
        }
        network.rebuild(&Roads::from_cells(cells.clone()));
        assert_eq!(bans(&network), 1);
        cells[1] = None;
        network.rebuild(&Roads::from_cells(cells));
        assert_eq!(bans(&network), 0);

        let mut restored = crossing();
        assert_eq!(restored.restore_bans(std::slice::from_ref(&name)), Ok(()));
        assert_eq!(bans(&restored), 1);
        assert_eq!(restored.restore_bans(&[name]), Err(Invalid("turn bans")));
    }
}
