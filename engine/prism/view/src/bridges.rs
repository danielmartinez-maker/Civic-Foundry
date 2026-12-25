//! Bridges where streets cross water. The city only knows streets, so this is how they look.

use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3};

use crate::land::Cover;
use crate::surface::write_corner;

/// Columns and rows, also beyond the map.
pub type Cell = (i32, i32);

/// To the east, south, west and north.
const WAYS: [Cell; 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// How thick decks are, how high their rails are and how wide.
const THICK: f32 = 0.05;
const RAIL: f32 = 0.036;
const EDGE: f32 = 0.018;
/// How far decks are above the water, one, two and more cells from the shore.
const CLEAR: [f32; 3] = [0.09, 0.15, 0.2];
/// Straight bridges from so many cells on have arches, and longer ones hang on cables.
const ARCH: usize = 3;
const CABLE: usize = 8;

/// What a part is made of. The graphics card gets it with each corner.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Street,
    Concrete,
    /// Of bridges that hang on cables.
    Red,
    Green,
}

impl Part {
    fn code(self) -> f32 {
        match self {
            Self::Street => 1.0,
            Self::Concrete => 0.0,
            Self::Red => -0.5,
            Self::Green => -1.0,
        }
    }
}

/// What bridges have to know of the land.
pub struct Site<'a> {
    pub street: &'a dyn Fn(Cell) -> Option<Cover>,
    /// The ground, below water, too.
    pub ground: &'a dyn Fn(Vec2) -> f32,
    pub water: &'a dyn Fn(Vec2) -> f32,
}

/// The part of a bridge in one cell.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Deck {
    /// In the middle.
    up: f32,
    /// At the sides that a street goes to, how high the left and the right end of the side are,
    /// to the east and to the south or the other way round.
    arms: [Option<(f32, f32)>; 4],
    /// Half of how wide the deck is.
    wide: f32,
    kind: Cover,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bridges {
    decks: BTreeMap<Cell, Deck>,
    /// Corners of triangles like those of the ground, three for each.
    pub surface: Vec<u8>,
    /// The highest place of a deck.
    pub top: f32,
}

fn next((x, y): Cell, (dx, dy): Cell) -> Cell {
    (x + dx, y + dy)
}

/// A place in a cell, to the east and to the south of its middle.
fn place((x, y): Cell, at: Vec2) -> Vec2 {
    Vec2::new(x as f32 + at.x, -(y as f32) - at.y)
}

/// The middle of a side of a cell, and the way from its left end to its right one.
fn side(way: usize) -> (Vec2, Vec2) {
    let (dx, dy) = WAYS[way];
    let out = Vec2::new(dx as f32, dy as f32);
    (out * 0.5, Vec2::new(out.y.abs(), out.x.abs()))
}

impl Deck {
    fn is_straight(&self) -> Option<usize> {
        match self.arms {
            [Some(_), None, Some(_), None] => Some(0),
            [None, Some(_), None, Some(_)] => Some(1),
            _ => None,
        }
    }

    /// Whether the deck is there, at a place from the middle of the cell.
    fn is_on(&self, at: Vec2) -> bool {
        let wide = self.wide + 1e-4;
        let is_in = |it: f32| it.abs() <= wide;
        let along = |it: f32, ahead: usize, back: usize| {
            it.abs() <= 0.5 + 1e-4 && self.arms[if it > 0.0 { ahead } else { back }].is_some()
        };
        is_in(at.x) && is_in(at.y)
            || is_in(at.y) && along(at.x, 0, 2)
            || is_in(at.x) && along(at.y, 1, 3)
    }

    fn end(&self, way: usize, across: f32) -> Option<f32> {
        let (left, right) = self.arms[way]?;
        Some(left + (right - left) * (across + self.wide) / (2.0 * self.wide))
    }

    fn height(&self, at: Vec2) -> f32 {
        if let Some(axis) = self.is_straight() {
            let (along, across) = if axis == 0 {
                (at.x, at.y)
            } else {
                (at.y, at.x)
            };
            let ends = [axis, axis + 2].map(|it| self.end(it, across).unwrap_or(self.up));
            let [ahead, back] = ends;
            let bend = 2.0 * (ahead + back - 2.0 * self.up);
            return self.up + along * ((ahead - back) + along * bend);
        }
        // Nearer to a side, more as high as there.
        let (mut sum, mut weights) = (self.up * 16.0, 16.0);
        for way in 0..4 {
            let (middle, right) = side(way);
            if let Some(end) = self.end(way, at.dot(right)) {
                // From 0 at the side to 1 at the other one.
                let away = (0.5 - at.dot(middle * 2.0)).max(1e-3);
                let weight = 1.0 / (away * away);
                sum += end * weight;
                weights += weight;
            }
        }
        sum / weights
    }
}

fn width(kind: Cover) -> f32 {
    match kind {
        Cover::Arterial => 0.46,
        Cover::Collector => 0.37,
        _ => 0.32,
    }
}

impl Bridges {
    /// `cells` are those where a street crosses water.
    pub fn over(cells: &[Cell], site: &Site) -> Self {
        let mut decks = BTreeMap::new();
        for &cell in cells {
            if let Some(kind) = (site.street)(cell) {
                let deck = Deck {
                    up: 0.0,
                    arms: [None; 4],
                    wide: width(kind),
                    kind,
                };
                decks.insert(cell, deck);
            }
        }
        if decks.is_empty() {
            return Self::default();
        }
        let heights = heights(&decks, site);
        for (&cell, deck) in &mut decks {
            deck.up = heights[&cell];
            for (way, &to) in WAYS.iter().enumerate() {
                let beside = next(cell, to);
                deck.arms[way] = if let Some(other) = heights.get(&beside) {
                    let up = (deck.up + other) / 2.0;
                    Some((up, up))
                } else if (site.street)(beside).is_some() {
                    let (middle, right) = side(way);
                    let end = |it: f32| (site.ground)(place(cell, middle + right * it));
                    Some((end(-deck.wide), end(deck.wide)))
                } else {
                    None
                };
            }
        }
        let mut bridges = Self {
            decks,
            surface: Vec::new(),
            top: f32::MIN,
        };
        let tops = bridges.decks.values().flat_map(|deck| {
            let ends = deck.arms.iter().flatten().flat_map(|it| [it.0, it.1]);
            ends.chain([deck.up])
        });
        bridges.top = tops.fold(f32::MIN, f32::max);
        bridges.surface = bridges.build(site);
        bridges
    }

    /// How high the deck of a bridge is at some place.
    pub fn height(&self, at: Vec2) -> Option<f32> {
        if self.decks.is_empty() {
            return None;
        }
        let cell = ((at.x + 0.5).floor(), (0.5 - at.y).floor());
        let deck = self.decks.get(&(cell.0 as i32, cell.1 as i32))?;
        let at = Vec2::new(at.x - cell.0, -at.y - cell.1);
        deck.is_on(at).then(|| deck.height(at))
    }

    fn build(&self, site: &Site) -> Vec<u8> {
        let mut out = Builder::default();
        let spans = self.spans();
        for (&cell, deck) in &self.decks {
            deck_of(cell, deck, &mut out);
        }
        let mut hanging: Vec<Cell> = Vec::new();
        for (cells, axis) in spans {
            let kind = self.decks[&cells[0]].kind;
            if cells.len() >= ARCH && kind != Cover::Local {
                self.hang(&cells, axis, site, &mut out);
                hanging.extend(cells);
            }
        }
        hanging.sort_unstable();
        for (&cell, deck) in &self.decks {
            if hanging.binary_search(&cell).is_err() {
                let run = match deck.is_straight() {
                    Some(1) => Vec2::Y,
                    _ => Vec2::X,
                };
                pillars(cell, deck, Vec2::ZERO, run, site, &mut out);
            }
        }
        out.0
    }

    /// The straight parts, from their western or northern end, each with its axis.
    fn spans(&self) -> Vec<(Vec<Cell>, usize)> {
        let mut spans = Vec::new();
        for (&cell, deck) in &self.decks {
            let Some(axis) = deck.is_straight() else {
                continue;
            };
            let same = |it: &Cell| {
                let other = self.decks.get(it);
                other.is_some_and(|it| it.is_straight() == Some(axis) && it.kind == deck.kind)
            };
            if same(&next(cell, WAYS[axis + 2])) {
                continue;
            }
            let cells = std::iter::successors(Some(cell), |&it| Some(next(it, WAYS[axis])));
            spans.push((cells.take_while(same).collect(), axis));
        }
        spans
    }

    /// Arches or towers with cables that carry a straight part.
    fn hang(&self, cells: &[Cell], axis: usize, site: &Site, out: &mut Builder) {
        let count = cells.len() as f32;
        let (run, across) = if axis == 0 {
            (Vec2::X, Vec2::Y)
        } else {
            (Vec2::Y, Vec2::X)
        };
        let wide = self.decks[&cells[0]].wide + EDGE + 0.016;
        let deck = |along: f32| {
            let at = (along.floor() as usize).min(cells.len() - 1);
            let deck = &self.decks[&cells[at]];
            let on = run * (along - at as f32 - 0.5);
            (cells[at], on, deck.height(on))
        };
        let point = |along: f32, aside: f32, up: f32| {
            let (cell, on, deck) = deck(along);
            place(cell, on + across * aside).extend(deck + up)
        };
        let is_long = cells.len() >= CABLE;
        let (part, thick) = if is_long {
            (Part::Red, 0.012)
        } else {
            (Part::Green, 0.024)
        };
        let towers = [0.22, 0.78].map(|it| (count * it).round());
        let tall = (0.13 * count).clamp(0.8, 1.7);
        let rise = |along: f32| {
            if !is_long {
                let share = along / count;
                return 0.17 * count * 4.0 * share * (1.0 - share);
            }
            let [first, last] = towers;
            // From the ends up to the towers, and sagging between them.
            if along < first {
                tall * along / first
            } else if along > last {
                tall * (count - along) / (count - last)
            } else {
                let from_middle = (2.0 * along - first - last) / (last - first);
                0.07 + (tall - 0.07) * from_middle * from_middle
            }
        };
        let steps = cells.len() * 4;
        for aside in [-wide, wide] {
            for step in 0..steps {
                let [from, to] = [step, step + 1].map(|it| it as f32 / 4.0);
                let ends = [from, to].map(|it| point(it, aside, rise(it)));
                out.beam(ends[0], ends[1], thick, part);
                if step % 2 == 0 && rise(from) > 0.06 {
                    let foot = point(from, aside, 0.0);
                    out.beam(foot, foot.with_z(ends[0].z), 0.005, part);
                }
            }
        }
        if is_long {
            for along in towers {
                let (cell, on, up) = deck(along);
                for aside in [-wide, wide] {
                    let at = place(cell, on + across * aside);
                    let foot = at.extend((site.ground)(at) - 0.05);
                    out.beam(foot, at.extend(up + tall + 0.04), 0.045, part);
                }
                for high in [0.42, 0.98] {
                    let ends = [-wide, wide].map(|it| point(along, it, tall * high));
                    out.beam(ends[0], ends[1], 0.03, part);
                }
            }
            return;
        }
        for step in 1..cells.len() * 2 {
            let along = step as f32 / 2.0;
            // High enough for trucks.
            if rise(along) > 0.24 {
                let ends = [-wide, wide].map(|it| point(along, it, rise(along)));
                out.beam(ends[0], ends[1], 0.014, part);
            }
        }
        for along in [0.12, count - 0.12] {
            let (cell, on, _) = deck(along);
            let deck = &self.decks[&cell];
            pillars(cell, deck, on, run, site, out);
        }
    }
}

/// How high the middles of all decks are: between their ends, but well above the water.
fn heights(decks: &BTreeMap<Cell, Deck>, site: &Site) -> BTreeMap<Cell, f32> {
    let is_shore = |cell: &Cell| {
        let mut beside = WAYS.iter().map(|&it| next(*cell, it));
        beside.any(|it| !decks.contains_key(&it) && (site.street)(it).is_some())
    };
    // How many cells each is from the shore, along the bridge.
    let mut away: BTreeMap<Cell, usize> = BTreeMap::new();
    let mut reached: Vec<Cell> = decks.keys().copied().filter(is_shore).collect();
    let mut steps = 0;
    while !reached.is_empty() {
        away.extend(reached.iter().map(|&it| (it, steps)));
        let beside = reached
            .iter()
            .flat_map(|&cell| WAYS.map(|it| next(cell, it)));
        let mut further: Vec<_> = beside
            .filter(|it| decks.contains_key(it) && !away.contains_key(it))
            .collect();
        further.sort_unstable();
        further.dedup();
        reached = further;
        steps += 1;
    }
    let lowest = |cell: &Cell| {
        let steps = away.get(cell).copied().unwrap_or(0).min(CLEAR.len() - 1);
        let middle = place(*cell, Vec2::ZERO);
        ((site.water)(middle) + CLEAR[steps]).max((site.ground)(middle) + 0.03)
    };
    let lowest: BTreeMap<_, _> = decks.keys().map(|it| (*it, lowest(it))).collect();
    let mut heights = lowest.clone();
    // Each goes to the middle of those beside it, which soon changes nothing any more.
    for _ in 0..300 {
        let mut most = 0.0_f32;
        for cell in decks.keys() {
            let (mut sum, mut count) = (0.0, 0.0);
            for (way, &to) in WAYS.iter().enumerate() {
                let beside = next(*cell, to);
                let up = heights.get(&beside).copied().or_else(|| {
                    (site.street)(beside)?;
                    Some((site.ground)(place(*cell, side(way).0)))
                });
                if let Some(up) = up {
                    sum += up;
                    count += 1.0;
                }
            }
            if count > 0.0 {
                let up = (sum / count).max(lowest[cell]);
                most = most.max((up - heights[cell]).abs());
                heights.insert(*cell, up);
            }
        }
        if most < 1e-4 {
            break;
        }
    }
    heights
}

/// The street, its sides and its rails.
fn deck_of(cell: Cell, deck: &Deck, out: &mut Builder) {
    let wide = deck.wide;
    let mut lines = vec![-0.5, -(0.5 + wide) / 2.0];
    lines.extend((0..=6).map(|it| wide * (it as f32 / 3.0 - 1.0)));
    lines.extend([f32::midpoint(0.5, wide), 0.5]);
    let is_on = |column: usize, row: usize| {
        let middle = |it: usize| f32::midpoint(lines[it], lines[it + 1]);
        deck.is_on(Vec2::new(middle(column), middle(row)))
    };
    let point = |at: Vec2| place(cell, at).extend(deck.height(at));
    let count = lines.len() - 1;
    for row in 0..count {
        for column in 0..count {
            if !is_on(column, row) {
                continue;
            }
            let (west, east) = (lines[column], lines[column + 1]);
            let (north, south) = (lines[row], lines[row + 1]);
            let corners = [(west, north), (west, south), (east, south), (east, north)];
            let corners = corners.map(|(x, y)| Vec2::new(x, y));
            let normals = corners.map(|at| {
                let slope = |by: Vec2| (deck.height(at + by) - deck.height(at - by)) / 0.02;
                Vec3::new(-slope(Vec2::X * 0.01), slope(Vec2::Y * 0.01), 1.0).normalize()
            });
            out.smooth(corners.map(point), normals, Part::Street);
            // A rail where the deck ends beside the street.
            let sides = [
                (0, column + 1 < count && is_on(column + 1, row)),
                (1, row + 1 < count && is_on(column, row + 1)),
                (2, column > 0 && is_on(column - 1, row)),
                (3, row > 0 && is_on(column, row - 1)),
            ];
            for (way, has_more) in sides {
                let [a, b] = match way {
                    0 => [corners[3], corners[2]],
                    1 => [corners[1], corners[2]],
                    2 => [corners[0], corners[1]],
                    _ => [corners[0], corners[3]],
                };
                let (middle, _) = side(way);
                let is_end = a.dot(middle * 2.0) > 0.4999 && deck.arms[way].is_some();
                if has_more {
                    continue;
                }
                let push = place((0, 0), middle * 2.0);
                let [a, b] = [a, b].map(point);
                if is_end {
                    // Hides what is below where the street comes from land.
                    let low = Vec3::Z * (THICK + 0.03);
                    out.quad([a, b, b - low, a - low], push.extend(0.0), Part::Concrete);
                    continue;
                }
                let up = Vec3::Z * RAIL;
                let away = (push * EDGE).extend(0.0);
                let low = Vec3::Z * THICK;
                let inward = (-push).extend(0.0);
                out.quad([a, b, b + up, a + up], inward, Part::Concrete);
                let top = [a + up, b + up, b + up + away, a + up + away];
                out.quad(top, Vec3::Z, Part::Concrete);
                let outside = [a + up + away, b + up + away, b - low + away, a - low + away];
                out.quad(outside, -inward, Part::Concrete);
            }
        }
    }
}

/// Two pillars below a deck, with a beam on them.
fn pillars(cell: Cell, deck: &Deck, on: Vec2, run: Vec2, site: &Site, out: &mut Builder) {
    let across = Vec2::new(run.y, run.x);
    let top = deck.height(on) - THICK;
    let ends = [-0.8, 0.8].map(|it| place(cell, on + across * deck.wide * it));
    let level = top - 0.012;
    if ends.iter().all(|&it| (site.ground)(it) > level - 0.02) {
        return;
    }
    let low = |at: Vec2| at.extend(level);
    out.beam(low(ends[0]), low(ends[1]), 0.024, Part::Concrete);
    for share in [0.2, 0.8] {
        let at = ends[0].lerp(ends[1], share);
        let foot = at.extend((site.ground)(at) - 0.03);
        out.beam(foot, low(at), 0.028, Part::Concrete);
    }
}

/// Collects triangles.
#[derive(Default)]
struct Builder(Vec<u8>);

impl Builder {
    /// Four corners in a circle, seen from where the normals point.
    fn smooth(&mut self, corners: [Vec3; 4], normals: [Vec3; 4], part: Part) {
        let [a, b, c, _] = corners;
        let faces = (b - a).cross(c - a).dot(normals[0]) > 0.0;
        let order = if faces {
            [0, 1, 2, 0, 2, 3]
        } else {
            [0, 2, 1, 0, 3, 2]
        };
        for at in order {
            write_corner(corners[at], normals[at], part.code(), &mut self.0);
        }
    }

    fn quad(&mut self, corners: [Vec3; 4], normal: Vec3, part: Part) {
        self.smooth(corners, [normal; 4], part);
    }

    /// A square beam between two places, `thick` on each side of the line.
    fn beam(&mut self, from: Vec3, to: Vec3, thick: f32, part: Part) {
        let along = (to - from).normalize_or(Vec3::Z);
        let aside = along.cross(Vec3::Z);
        let aside = if aside.length() < 0.01 {
            Vec3::X
        } else {
            aside.normalize()
        };
        let up = aside.cross(along);
        let around = |quarter: usize| {
            let (sin, cos) = (quarter as f32 * FRAC_PI_2 + PI / 4.0).sin_cos();
            (aside * cos + up * sin) * thick * std::f32::consts::SQRT_2
        };
        for quarter in 0..4 {
            let (a, b) = (around(quarter), around(quarter + 1));
            let normal = (a + b).normalize();
            self.quad([from + a, from + b, to + b, to + a], normal, part);
        }
        for (end, way) in [(from, -along), (to, along)] {
            self.quad([0, 1, 2, 3].map(|it| end + around(it)), way, part);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lake with land around it, and streets on some cells.
    fn over(streets: &[(Cell, Cover)], lake: impl Fn(Cell) -> bool, tilt: f32) -> Bridges {
        let ground = |at: Vec2| {
            let cell = ((at.x + 0.5).floor() as i32, (0.5 - at.y).floor() as i32);
            // Banks slope down from the side of a cell.
            let off = (at - place(cell, Vec2::ZERO)).abs().max_element();
            let deep = ((0.5 - off) * 4.0).clamp(0.0, 1.0);
            at.x * tilt - if lake(cell) { 0.12 * deep } else { 0.0 }
        };
        let street = |cell| streets.iter().find(|it| it.0 == cell).map(|it| it.1);
        let cells: Vec<_> = streets
            .iter()
            .map(|it| it.0)
            .filter(|&it| lake(it))
            .collect();
        let water = |at: Vec2| at.x * tilt - 0.02;
        let site = Site {
            street: &street,
            ground: &ground,
            water: &water,
        };
        Bridges::over(&cells, &site)
    }

    fn line(length: i32, kind: Cover) -> Vec<(Cell, Cover)> {
        (0..length).map(|x| ((x, 0), kind)).collect()
    }

    #[test]
    fn decks_go_from_bank_to_bank_without_steps() {
        for (length, tilt) in [(3, 0.0), (3, 0.3), (5, 0.1), (12, 0.0), (20, 0.05)] {
            let last = length - 1;
            let lake = |(x, _): Cell| x > 0 && x < last;
            let bridges = over(&line(length, Cover::Arterial), lake, tilt);
            let height = |x: f32| bridges.height(Vec2::new(x, 0.1));
            assert_eq!(height(0.4), None);
            let (first, end) = (0.5001, last as f32 - 0.5001);
            for x in [first, end] {
                assert!(
                    (height(x).expect("a deck") - x * tilt).abs() < 0.01,
                    "{length}"
                );
            }
            let steps = (length * 100) as f32;
            let mut before = height(first).expect("a deck");
            for step in 1..=steps as i32 {
                let x = first + (end - first) * step as f32 / steps;
                let now = height(x).expect("a deck");
                assert!((now - before).abs() < 0.0075, "{length} {x} {before} {now}");
                assert!(now >= x * tilt - 0.02, "{length} {x} is under water");
                before = now;
            }
            let middle = last as f32 / 2.0;
            assert!(height(middle).expect("a deck") > middle * tilt + 0.05);
        }
    }

    #[test]
    fn junctions_and_ends_on_water_have_decks() {
        let mut streets = line(7, Cover::Local);
        streets.extend((1..5).map(|y| ((3, y), Cover::Collector)));
        let lake = |(x, y): Cell| y > -3 && x > 0 && x < 6;
        let bridges = over(&streets, lake, 0.0);
        // Cells meet at the same height, whatever their form.
        for ((x, y), _) in streets.iter().filter(|it| lake(it.0)) {
            for (way, &(dx, dy)) in WAYS.iter().enumerate() {
                let beside = (x + dx, y + dy);
                if !lake(beside) || !streets.iter().any(|it| it.0 == beside) {
                    continue;
                }
                let (middle, right) = side(way);
                for aside in [-0.3, 0.0, 0.3] {
                    let at = |out: f32| {
                        let it = middle * out + right * aside;
                        bridges.height(place((*x, *y), it)).expect("a deck")
                    };
                    assert!((at(0.999) - at(1.001)).abs() < 0.003, "{x} {y} {way}");
                }
            }
        }
        // The end of the pier, but nothing beside it.
        assert!(bridges.height(Vec2::new(3.0, -4.2)).is_some());
        assert!(bridges.height(Vec2::new(3.45, -4.0)).is_none());
        assert!(bridges.height(Vec2::new(3.0, -4.45)).is_none());
    }

    #[test]
    fn long_bridges_of_wide_streets_have_arches_and_longer_ones_cables() {
        let corners = |length: i32, kind| {
            let lake = |(x, _): Cell| x > 0 && x < length - 1;
            let bridges = over(&line(length, kind), lake, 0.0);
            let mut kinds: Vec<i8> = Vec::new();
            let mut top = f32::MIN;
            for corner in bridges.surface.as_chunks::<16>().0 {
                let z = f32::from_le_bytes([corner[8], corner[9], corner[10], corner[11]]);
                assert!(z.is_finite());
                top = top.max(z);
                kinds.push(corner[15] as i8);
            }
            assert!(kinds.len().is_multiple_of(3));
            kinds.sort_unstable();
            kinds.dedup();
            (kinds, top - bridges.top)
        };
        let (short, low) = corners(3, Cover::Arterial);
        assert_eq!(short, [0, 127]);
        assert!(low < 0.05);
        let (arch, middle) = corners(7, Cover::Arterial);
        assert_eq!(arch, [-127, 0, 127]);
        let (cables, high) = corners(14, Cover::Collector);
        assert_eq!(cables, [-64, 0, 127]);
        assert!(low < middle && middle < high);
        assert_eq!(corners(14, Cover::Local).0, [0, 127]);
    }

    #[test]
    fn no_streets_on_water_need_nothing() {
        let bridges = over(&line(5, Cover::Local), |_| false, 0.0);
        assert_eq!(bridges, Bridges::default());
        assert_eq!(bridges.height(Vec2::ZERO), None);
    }
}
