//! A read-only grid street directory. The road owner holds the only map.
//! Names label an axis, not a promise that separated stretches connect.

use prism_city::roads::RoadKind;

const ROOTS: [&str; 16] = [
    "Alder", "Birch", "Cedar", "Dogwood", "Elm", "Fir", "Grove", "Hawthorn", "Ivy", "Juniper",
    "Linden", "Maple", "Oak", "Pine", "Rowan", "Willow",
];

fn axis_name(index: usize, vertical: bool) -> String {
    let root = ROOTS[index % ROOTS.len()];
    let kind = if vertical { "Avenue" } else { "Street" };
    let band = index / ROOTS.len();
    match band {
        0 => format!("{root} {kind}"),
        1 => format!("Lower {root} {kind}"),
        2 => format!("Upper {root} {kind}"),
        _ => format!("{root} {kind} {n}", n = band + 1),
    }
}

struct Neighbors {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
}

impl Neighbors {
    fn horizontal(&self) -> bool {
        self.left || self.right
    }
    fn vertical(&self) -> bool {
        self.up || self.down
    }

    fn of(cells: &[Option<RoadKind>], width: usize, cell: usize) -> Option<Self> {
        if width == 0 || cells.get(cell)?.is_none() {
            return None;
        }
        let x = cell % width;
        let exists = |n: usize| cells.get(n).is_some_and(Option::is_some);
        Some(Self {
            left: x > 0 && exists(cell - 1),
            right: x + 1 < width && exists(cell + 1),
            up: cell >= width && exists(cell - width),
            down: cell.checked_add(width).is_some_and(exists),
        })
    }
}

pub(crate) struct Address {
    horizontal: Option<String>,
    vertical: Option<String>,
}

impl Address {
    pub(crate) fn caption(&self) -> String {
        match (&self.horizontal, &self.vertical) {
            (Some(h), Some(v)) => format!("{h} & {v}"),
            (Some(n), _) | (_, Some(n)) => n.clone(),
            _ => "Isolated road cell".to_owned(),
        }
    }
}

pub(crate) fn at(cells: &[Option<RoadKind>], width: usize, cell: usize) -> Option<Address> {
    let n = Neighbors::of(cells, width, cell)?;
    Some(Address {
        horizontal: n.horizontal().then(|| axis_name(cell / width, false)),
        vertical: n.vertical().then(|| axis_name(cell % width, true)),
    })
}

/// Explicit paired names have stronger semantics than a bag-of-words search.
pub(crate) enum Pair {
    Fuzzy,
    Absent,
    Found { title: String, cell: usize },
}

pub(crate) fn pair(cells: &[Option<RoadKind>], width: usize, query: &str) -> Pair {
    let folded = query.to_ascii_lowercase();
    let Some((left, right)) = ["&", " at ", " and "]
        .iter()
        .find_map(|s| folded.split_once(s))
    else {
        return Pair::Fuzzy;
    };
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let (left, right) = (norm(left), norm(right));
    let has = |s: &str, k: &str| s.split_whitespace().any(|word| word == k);
    let (street, avenue) = if has(&left, "street") && has(&right, "avenue") {
        (left, right)
    } else if has(&right, "street") && has(&left, "avenue") {
        (right, left)
    } else {
        return Pair::Fuzzy;
    };
    if width == 0 {
        return Pair::Absent;
    }
    let x = (0..width.min(cells.len())).find(|&i| axis_name(i, true).eq_ignore_ascii_case(&avenue));
    let y = (0..cells.len().div_ceil(width))
        .find(|&i| axis_name(i, false).eq_ignore_ascii_case(&street));
    let (Some(x), Some(y)) = (x, y) else {
        return Pair::Absent;
    };
    let cell = y * width + x;
    match Neighbors::of(cells, width, cell) {
        Some(n) if n.horizontal() && n.vertical() => Pair::Found {
            title: format!("{} & {}", axis_name(y, false), axis_name(x, true)),
            cell,
        },
        _ => Pair::Absent,
    }
}

/// One result for each contiguous straight stretch (its midpoint is the target),
/// and one precise target per meeting of two named streets. Never bridges a gap.
pub(crate) fn visit(
    cells: &[Option<RoadKind>],
    width: usize,
    mut emit: impl FnMut(&'static str, String, usize),
) {
    if width == 0 || cells.is_empty() {
        return;
    }
    let height = cells.len().div_ceil(width);
    let horizontal: Vec<_> = (0..height).map(|y| axis_name(y, false)).collect();
    let vertical: Vec<_> = (0..width.min(cells.len()))
        .map(|x| axis_name(x, true))
        .collect();
    for (cell, value) in cells.iter().enumerate() {
        if value.is_none() {
            continue;
        }
        let Some(n) = Neighbors::of(cells, width, cell) else {
            continue;
        };
        let (x, y) = (cell % width, cell / width);
        if !n.left && n.right {
            let mut last = x + 1;
            while last + 1 < width && cells.get(y * width + last + 1).is_some_and(Option::is_some) {
                last += 1;
            }
            emit(
                "Named street",
                format!("{} · ({x}, {y}) to ({last}, {y})", horizontal[y]),
                cell + (last - x) / 2,
            );
        }
        if !n.up && n.down {
            let mut last = y + 1;
            while last + 1 < height
                && cells
                    .get((last + 1) * width + x)
                    .is_some_and(Option::is_some)
            {
                last += 1;
            }
            emit(
                "Named street",
                format!("{} · ({x}, {y}) to ({x}, {last})", vertical[x]),
                cell + ((last - y) / 2) * width,
            );
        }
        if n.horizontal() && n.vertical() {
            emit(
                "Cross streets",
                format!("{} & {}", horizontal[y], vertical[x]),
                cell,
            );
        }
    }
}

// Keep unrelated searches cheap: a name, a directory word or one of its prefixes
// must be present. Numeric coordinates alone keep using the original tile search.
pub(crate) fn requested(typed: &[String]) -> bool {
    typed.iter().any(|q| {
        ROOTS.iter().any(|n| n.to_ascii_lowercase().starts_with(q))
            || [
                "street",
                "avenue",
                "cross",
                "crossing",
                "junction",
                "directory",
                "upper",
                "lower",
            ]
            .iter()
            .any(|w| w.starts_with(q))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(rows: &[&str]) -> Vec<Option<RoadKind>> {
        rows.iter()
            .flat_map(|r| r.bytes().map(|b| (b == b'#').then_some(RoadKind::Local)))
            .collect()
    }

    #[test]
    fn disconnected_stretches_never_bridge_gaps_or_wrap_rows() {
        let cells = map(&["##..##", "#.....", ".....#"]);
        let mut result = Vec::new();
        visit(&cells, 6, |kind, name, cell| {
            result.push((kind, name, cell))
        });
        let stretches: Vec<_> = result.iter().filter(|r| r.0 == "Named street").collect();
        assert_eq!(stretches.len(), 3);
        assert_eq!(stretches.iter().map(|r| r.2).collect::<Vec<_>>(), [0, 0, 4]);
        assert!(stretches[2].1.contains("(4, 0) to (5, 0)"));
        let corners: Vec<_> = result
            .iter()
            .filter(|r| r.0 == "Cross streets")
            .map(|r| r.2)
            .collect();
        assert_eq!(corners, [0]);
        assert_eq!(at(&cells, 6, 17).unwrap().caption(), "Isolated road cell");
        assert!(at(&cells, 6, 3).is_none());
        assert!(at(&cells, 6, 18).is_none());
        assert!(at(&cells, 0, 0).is_none());
    }

    #[test]
    fn same_axis_survives_growth_and_has_no_name_collisions() {
        let mut before = map(&[".....", ".##..", "....."]);
        let n = at(&before, 5, 6).unwrap().caption();
        before[5] = Some(RoadKind::Collector);
        before[8] = Some(RoadKind::Arterial);
        assert_eq!(at(&before, 5, 6).unwrap().caption(), n);
        let names: std::collections::BTreeSet<_> = (0..300)
            .flat_map(|i| [axis_name(i, false), axis_name(i, true)])
            .collect();
        assert_eq!(names.len(), 600);
    }
}
