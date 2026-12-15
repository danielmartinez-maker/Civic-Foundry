//! Derived, in-memory bounds for the P2A mirror.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bounds {
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
}

impl Bounds {
    pub(crate) fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub(crate) fn from_points(points: impl IntoIterator<Item = (f64, f64)>) -> Option<Self> {
        points
            .into_iter()
            .map(|(x, y)| Self::new(x, y, x, y))
            .reduce(Self::union)
    }

    fn union(self, other: Self) -> Self {
        Self::new(
            self.min_x.min(other.min_x),
            self.min_y.min(other.min_y),
            self.max_x.max(other.max_x),
            self.max_y.max(other.max_y),
        )
    }

    fn overlaps(self, other: Self) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
    }

    fn midpoint(self, along_x: bool) -> f64 {
        if along_x {
            self.min_x.midpoint(self.max_x)
        } else {
            self.min_y.midpoint(self.max_y)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum NodeContents {
    Entries(Range<usize>),
    Branch { left: usize, right: usize },
}

#[derive(Clone, Debug, PartialEq)]
struct Node {
    bounds: Bounds,
    contents: NodeContents,
}

/// Balanced tree with a handful of entries per leaf. Entries live in one
/// buffer and range queries skip whole subtrees outside the requested bounds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BoundsIndex<T> {
    entries: Vec<(Bounds, T)>,
    nodes: Vec<Node>,
    root: Option<usize>,
}

impl<T> BoundsIndex<T> {
    pub(crate) fn new(mut entries: Vec<(Bounds, T)>) -> Self {
        let mut nodes = Vec::new();
        let root = (!entries.is_empty()).then(|| build_node(&mut entries, 0, &mut nodes));
        Self {
            entries,
            nodes,
            root,
        }
    }

    pub(crate) fn visit<'a>(&'a self, query: Bounds, mut visit: impl FnMut(&'a T)) {
        if let Some(root) = self.root {
            self.visit_node(root, query, &mut visit);
        }
    }

    fn visit_node<'a>(&'a self, index: usize, query: Bounds, visit: &mut impl FnMut(&'a T)) {
        let node = &self.nodes[index];
        if !node.bounds.overlaps(query) {
            return;
        }
        match &node.contents {
            NodeContents::Entries(range) => {
                for (bounds, value) in &self.entries[range.clone()] {
                    if bounds.overlaps(query) {
                        visit(value);
                    }
                }
            }
            NodeContents::Branch { left, right } => {
                self.visit_node(*left, query, visit);
                self.visit_node(*right, query, visit);
            }
        }
    }
}

fn build_node<T>(entries: &mut [(Bounds, T)], offset: usize, nodes: &mut Vec<Node>) -> usize {
    const LEAF_CAPACITY: usize = 8;
    let bounds = entries
        .iter()
        .map(|entry| entry.0)
        .reduce(Bounds::union)
        .expect("spatial nodes contain at least one entry");
    let contents = if entries.len() <= LEAF_CAPACITY {
        NodeContents::Entries(offset..offset + entries.len())
    } else {
        let mid = entries.len() / 2;
        let along_x = bounds.max_x - bounds.min_x >= bounds.max_y - bounds.min_y;
        entries.select_nth_unstable_by(mid, |a, b| {
            a.0.midpoint(along_x).total_cmp(&b.0.midpoint(along_x))
        });
        let (left, right) = entries.split_at_mut(mid);
        NodeContents::Branch {
            left: build_node(left, offset, nodes),
            right: build_node(right, offset + mid, nodes),
        }
    };
    let index = nodes.len();
    nodes.push(Node { bounds, contents });
    index
}
