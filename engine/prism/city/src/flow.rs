//! The most that pipes and lines can carry.

use std::collections::VecDeque;

/// The largest flow through pipes, by Dinic's algorithm. Many ways of sending it
/// can be equally good, so nodes and pipes must be added in the game's order.
#[derive(Default)]
pub struct Flow {
    /// The pipes at each node, both ways.
    nodes: Vec<Vec<usize>>,
    /// A pipe and the same one backwards are next to each other.
    pipes: Vec<Pipe>,
}

struct Pipe {
    to: usize,
    room: u64,
}

impl Flow {
    pub fn add_node(&mut self) -> usize {
        self.nodes.push(Vec::new());
        self.nodes.len() - 1
    }

    pub fn connect(&mut self, from: usize, to: usize, units: u64) -> usize {
        let pipe = self.pipes.len();
        self.pipes.push(Pipe { to, room: units });
        self.pipes.push(Pipe { to: from, room: 0 });
        self.nodes[from].push(pipe);
        self.nodes[to].push(pipe + 1);
        pipe
    }

    /// A line that carries as much in either direction.
    pub fn connect_both_ways(&mut self, one: usize, other: usize, units: u64) -> usize {
        let pipe = self.connect(one, other, units);
        self.pipes[pipe + 1].room = units;
        pipe
    }

    /// Lets more through a pipe.
    pub fn widen(&mut self, pipe: usize, units: u64) {
        self.pipes[pipe].room += units;
    }

    /// What goes through a line for both ways once filled, whichever way that is.
    pub fn carried(&self, line: usize) -> u64 {
        self.pipes[line].room.abs_diff(self.pipes[line + 1].room) / 2
    }

    /// What goes through a pipe once filled.
    pub fn used(&self, pipe: usize) -> u64 {
        self.pipes[pipe + 1].room
    }

    pub fn fill(&mut self, source: usize, sink: usize) {
        loop {
            let levels = self.levels(source);
            if levels[sink].is_none() {
                return;
            }
            let mut next = vec![0; self.nodes.len()];
            while let Some(path) = self.find_path(source, sink, &levels, &mut next) {
                let rooms = path.iter().map(|&pipe| self.pipes[pipe].room);
                let units = rooms.min().unwrap_or(0);
                for pipe in path {
                    self.pipes[pipe].room -= units;
                    self.pipes[pipe ^ 1].room += units;
                }
            }
        }
    }

    /// The fewest pipes with room from the source to each node.
    fn levels(&self, source: usize) -> Vec<Option<usize>> {
        let mut levels = vec![None; self.nodes.len()];
        levels[source] = Some(0);
        let mut waiting = VecDeque::from([(source, 0)]);
        while let Some((node, level)) = waiting.pop_front() {
            for &pipe in &self.nodes[node] {
                let Pipe { to, room } = self.pipes[pipe];
                if room > 0 && levels[to].is_none() {
                    levels[to] = Some(level + 1);
                    waiting.push_back((to, level + 1));
                }
            }
        }
        levels
    }

    /// The pipes of a shortest path with room. `next` remembers which pipes of
    /// each node lead nowhere.
    fn find_path(
        &self,
        source: usize,
        sink: usize,
        levels: &[Option<usize>],
        next: &mut [usize],
    ) -> Option<Vec<usize>> {
        let mut path: Vec<usize> = Vec::new();
        let mut node = source;
        while node != sink {
            if let Some(&pipe) = self.nodes[node].get(next[node]) {
                let Pipe { to, room } = self.pipes[pipe];
                let is_onward = levels[node].is_some_and(|level| levels[to] == Some(level + 1));
                if room > 0 && is_onward {
                    path.push(pipe);
                    node = to;
                    continue;
                }
            } else {
                let last = path.pop()?;
                node = self.pipes[last ^ 1].to;
            }
            next[node] += 1;
        }
        Some(path)
    }
}
