//! The most that pipes and lines can carry.

/// The largest flow through pipes, by Dinic's algorithm. Many ways of sending it
/// can be equally good, so nodes and pipes must be added in the game's order.
#[derive(Default)]
pub struct Flow {
    nodes: usize,
    /// A pipe and the same one backwards are next to each other.
    pipes: Vec<Pipe>,
    /// Where the pipes of each node begin in `order`, once all are there.
    starts: Vec<u32>,
    /// The pipes at each node, both ways.
    order: Vec<u32>,
    /// What the search for ways has to know of those in `order`, next to each other in memory.
    doors: Vec<Door>,
    /// Where each pipe is in `order`.
    places: Vec<u32>,
}

/// A pipe as seen from the node that it leads away from.
#[derive(Clone, Copy)]
struct Door {
    to: u32,
    /// Whether the same pipe backwards has room.
    lets_in: bool,
}

#[derive(Clone, Copy)]
struct Pipe {
    to: u32,
    room: u64,
}

/// Where no way leads.
const FAR: u32 = u32::MAX;

impl Flow {
    pub fn add_node(&mut self) -> usize {
        self.nodes += 1;
        self.nodes - 1
    }

    pub fn connect(&mut self, from: usize, to: usize, units: u64) -> usize {
        let pipe = self.pipes.len();
        let end = |node: usize| u32::try_from(node).expect("fewer than 2^32 nodes");
        let (from, to) = (end(from), end(to));
        self.pipes.push(Pipe { to, room: units });
        self.pipes.push(Pipe { to: from, room: 0 });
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

    /// Puts the pipes of each node next to each other, in the order in which they were added.
    fn sort_pipes(&mut self) {
        if self.order.len() == self.pipes.len() && self.starts.len() == self.nodes + 1 {
            return;
        }
        let from = |pipe: usize| self.pipes[pipe ^ 1].to as usize;
        let mut starts = vec![0; self.nodes + 1];
        for pipe in 0..self.pipes.len() {
            starts[from(pipe) + 1] += 1;
        }
        for node in 0..self.nodes {
            starts[node + 1] += starts[node];
        }
        let mut next = starts.clone();
        let mut order = vec![0; self.pipes.len()];
        for pipe in 0..self.pipes.len() {
            let at = &mut next[from(pipe)];
            order[*at as usize] = pipe as u32;
            *at += 1;
        }
        self.places = vec![0; order.len()];
        for (place, &pipe) in order.iter().enumerate() {
            self.places[pipe as usize] = place as u32;
        }
        (self.starts, self.order) = (starts, order);
    }

    pub fn fill(&mut self, source: usize, sink: usize) {
        self.sort_pipes();
        let doors = self.order.iter().map(|&pipe| Door {
            to: self.pipes[pipe as usize].to,
            lets_in: self.pipes[pipe as usize ^ 1].room > 0,
        });
        self.doors = doors.collect();
        let mut left = Vec::new();
        let mut waiting = Vec::new();
        let mut next = Vec::new();
        let mut path = Vec::new();
        while self.measure(source, sink, &mut left, &mut waiting) {
            next.clear();
            next.extend_from_slice(&self.starts[..self.nodes]);
            path.clear();
            let mut node = source;
            while self.find_path(sink, &left, &mut next, &mut path, &mut node) {
                let rooms = path.iter().map(|&pipe| self.pipes[pipe as usize].room);
                let units = rooms.min().unwrap_or(0);
                let mut full = None;
                for (at, &pipe) in path.iter().enumerate() {
                    let pipe = pipe as usize;
                    self.pipes[pipe].room -= units;
                    self.pipes[pipe ^ 1].room += units;
                    self.doors[self.places[pipe] as usize].lets_in = true;
                    let is_open = self.pipes[pipe].room > 0;
                    self.doors[self.places[pipe ^ 1] as usize].lets_in = is_open;
                    if self.pipes[pipe].room == 0 && full.is_none() {
                        full = Some(at);
                    }
                }
                // The next path is the same up to the first pipe that is full now.
                let full = full.unwrap_or(0);
                node = self.pipes[path[full] as usize ^ 1].to as usize;
                path.truncate(full);
            }
        }
    }

    /// Finds the fewest pipes with room from each node to the sink, as far away as the
    /// source. Those who go one nearer with each pipe never have to turn back, but for pipes
    /// that others have filled. False if there is no way from the source.
    fn measure(
        &self,
        source: usize,
        sink: usize,
        left: &mut Vec<u32>,
        waiting: &mut Vec<u32>,
    ) -> bool {
        left.clear();
        left.resize(self.nodes, FAR);
        left[sink] = 0;
        waiting.clear();
        waiting.push(sink as u32);
        let mut at = 0;
        while let Some(&node) = waiting.get(at) {
            at += 1;
            let node = node as usize;
            if node == source {
                return true;
            }
            let doors = self.starts[node] as usize..self.starts[node + 1] as usize;
            for door in &self.doors[doors] {
                let before = door.to as usize;
                if door.lets_in && left[before] == FAR {
                    left[before] = left[node] + 1;
                    waiting.push(door.to);
                }
            }
        }
        false
    }

    /// Goes on from `node`, at the end of `path`, to the sink by a shortest path with room.
    /// `next` remembers which pipes of each node lead nowhere.
    fn find_path(
        &self,
        sink: usize,
        left: &[u32],
        next: &mut [u32],
        path: &mut Vec<u32>,
        node: &mut usize,
    ) -> bool {
        while *node != sink {
            if next[*node] < self.starts[*node + 1] {
                let pipe = self.order[next[*node] as usize];
                let Pipe { to, room } = self.pipes[pipe as usize];
                let to = to as usize;
                if room > 0 && left[to] != FAR && left[to] + 1 == left[*node] {
                    path.push(pipe);
                    *node = to;
                    continue;
                }
            } else {
                let Some(last) = path.pop() else {
                    return false;
                };
                *node = self.pipes[last as usize ^ 1].to as usize;
            }
            next[*node] += 1;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use prism_world::random::SeededRandom;

    use super::*;

    /// As the game did it at first: from the source, one path at a time.
    mod reference {
        use std::collections::VecDeque;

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
                        let is_onward =
                            levels[node].is_some_and(|level| levels[to] == Some(level + 1));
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
    }

    #[test]
    fn it_sends_as_much_by_the_same_ways_as_a_simple_search() {
        for seed in 0..300 {
            let mut random = SeededRandom::new(seed);
            let mut below = |count: usize| random.next_below(count as u32);
            let (mut fast, mut slow) = (Flow::default(), reference::Flow::default());
            let (columns, rows) = (2 + below(9), 2 + below(9));
            let streets = columns * rows;
            let buildings = below(40);
            for _ in 0..2 + streets + buildings {
                assert_eq!(fast.add_node(), slow.add_node());
            }
            let mut lines = Vec::new();
            for cell in 0..streets {
                let sides = [(cell % columns + 1 < columns, 1), (true, columns)];
                for (is_there, step) in sides {
                    if is_there && cell + step < streets && below(5) > 0 {
                        let units = below(30) as u64;
                        lines.push(fast.connect_both_ways(2 + cell, 2 + cell + step, units));
                        slow.connect_both_ways(2 + cell, 2 + cell + step, units);
                    }
                }
            }
            let mut pipes = Vec::new();
            for _ in 0..1 + below(3) {
                let (cell, units) = (2 + below(streets), below(90) as u64);
                pipes.push(fast.connect(0, cell, units));
                slow.connect(0, cell, units);
            }
            let mut taken = Vec::new();
            for building in 0..buildings {
                let node = 2 + streets + building;
                for _ in 0..1 + below(3) {
                    let cell = 2 + below(streets);
                    pipes.push(fast.connect(cell, node, 9));
                    slow.connect(cell, node, 9);
                }
                taken.push(fast.connect(node, 1, 0));
                slow.connect(node, 1, 0);
            }
            for _ in 0..3 {
                for &pipe in &taken {
                    let units = below(2) as u64 * below(9) as u64;
                    fast.widen(pipe, units);
                    slow.widen(pipe, units);
                }
                fast.fill(0, 1);
                slow.fill(0, 1);
                for &pipe in pipes.iter().chain(&taken) {
                    assert_eq!(fast.used(pipe), slow.used(pipe), "seed {seed}");
                }
                for &line in &lines {
                    assert_eq!(fast.carried(line), slow.carried(line), "seed {seed}");
                }
            }
        }
    }
}
