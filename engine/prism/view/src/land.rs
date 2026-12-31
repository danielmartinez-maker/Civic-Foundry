//! The ground as it is drawn: heights between the middles of cells, pads and water.

use std::rc::Rc;

use glam::{Vec2, Vec3};
use prism_city::city::City;
use prism_city::roads::RoadKind;
use prism_domain::world::types::Biome;

use crate::beyond::Beyond;
use crate::bridges::{Bridges, Cell, Site};

/// How many steps of the ground a cell is wide. Even, so that one is at its middle.
pub const FINE: usize = 4;
/// How much deeper the bed of a river is than its banks, in cells.
pub const DEPTH: f32 = 0.12;
/// How far below the banks its water is.
pub const DRAFT: f32 = 0.02;
/// From which wetness on one sees water, about the same as in the shader.
const SHORE: f32 = 0.45;
/// From which wetness on streets beyond the map need a bridge, as in the shader.
const CROSSED: f32 = 0.15;
/// How many cells beyond the map streets still have bridges.
const OUTSIDE: i32 = 40;

/// What covers a cell, as the graphics card knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd)]
#[repr(u8)]
pub enum Cover {
    Grass,
    Forest,
    Rock,
    Water,
    Local,
    Collector,
    Arterial,
    /// The lot of a building.
    Lot,
}

impl Cover {
    pub fn is_street(self) -> bool {
        matches!(self, Self::Local | Self::Collector | Self::Arterial)
    }

    fn of(biome: Biome) -> Self {
        match biome {
            Biome::Grass => Self::Grass,
            Biome::Forest => Self::Forest,
            Biome::Rock => Self::Rock,
            Biome::Water => Self::Water,
        }
    }
}

/// All that it is made from, to see whether it is still the same.
#[derive(Clone, Debug, PartialEq)]
pub struct Basis {
    /// In cells, to the east and to the south.
    pub size: (usize, usize),
    /// In cells above the lowest one.
    pub elevation: Vec<f32>,
    pub cover: Vec<Cover>,
    /// Whether a street crosses water there.
    pub crossed: Vec<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Land {
    basis: Basis,
    /// Row by row from the north, [`FINE`] for each cell and one more.
    heights: Vec<f32>,
    /// The lowest and the highest of them.
    ends: (f32, f32),
    /// Of the water, also where there is none.
    levels: Vec<f32>,
    /// From 0 to 1, how much of the ground around is under water.
    wet: Vec<f32>,
    pub beyond: Rc<Beyond>,
    pub bridges: Bridges,
}

impl Land {
    /// The heights are true to scale, times `exaggeration`.
    pub fn of(city: &City, exaggeration: f32) -> Self {
        let beyond = Rc::new(Beyond::of(Basis::natural_of(city, exaggeration)));
        Self::from(Basis::of(city, exaggeration), beyond)
    }

    /// The ground of the city now, or `None` if it is still this one.
    pub fn renewed(&self, city: &City, exaggeration: f32) -> Option<Self> {
        let basis = Basis::of(city, exaggeration);
        if basis == self.basis {
            return None;
        }
        let natural = Basis::natural_of(city, exaggeration);
        let beyond = if self.beyond.fits(&natural) {
            Rc::clone(&self.beyond)
        } else {
            Rc::new(Beyond::of(natural))
        };
        Some(Self::from(basis, beyond))
    }

    fn from(basis: Basis, beyond: Rc<Beyond>) -> Self {
        let (columns, rows) = (basis.size.0 * FINE + 1, basis.size.1 * FINE + 1);
        let mut land = Self {
            heights: Vec::with_capacity(columns * rows),
            levels: Vec::with_capacity(columns * rows),
            wet: Vec::with_capacity(columns * rows),
            ends: (0.0, 0.0),
            basis,
            beyond,
            bridges: Bridges::default(),
        };
        for row in 0..rows {
            for column in 0..columns {
                let wet = land.basis.wetness(column, row);
                let (x, y) = Basis::place(column, row);
                let level = land.basis.level(x, y);
                let ground = land.basis.height(column, row);
                land.wet.push(wet);
                land.levels.push(level - DRAFT);
                land.heights.push(ground - DEPTH * wet);
            }
        }
        let heights = || land.heights.iter().copied();
        land.ends = (
            heights().fold(land.beyond.ends.0, f32::min),
            heights().fold(land.beyond.ends.1, f32::max),
        );
        land.bridges = land.bridge();
        land
    }

    fn bridge(&self) -> Bridges {
        let (width, height) = (self.basis.size.0 as i32, self.basis.size.1 as i32);
        let index = |(x, y): Cell| {
            let is_on = x >= 0 && y >= 0 && x < width && y < height;
            is_on.then(|| (y * width + x) as usize)
        };
        let crossed = (0..width * height).filter(|&it| self.basis.crossed[it as usize]);
        let mut cells: Vec<Cell> = crossed.map(|it| (it % width, it / width)).collect();
        // Streets that leave the map go on over the rivers there.
        let exits = self.exits();
        let is_out = |cell: Cell| {
            exits.iter().find_map(|&((x, y), (dx, dy))| {
                let (ahead, down) = (cell.0 - x, cell.1 - y);
                let is_on = ahead * dy == down * dx && ahead * dx + down * dy > 0;
                let rim = index((x, y)).filter(|_| is_on)?;
                Some(self.basis.cover[rim])
            })
        };
        for &((x, y), (dx, dy)) in &exits {
            let out = (1..=OUTSIDE).map(|step| (x + dx * step, y + dy * step));
            cells.extend(out.filter(|&(x, y)| {
                let middle = Vec2::new(x as f32, -y as f32);
                let along = Vec2::new(dx as f32, -dy as f32);
                let mut places = (-4..=4).map(|it| middle + along * (it as f32 / 8.0));
                places.any(|it| self.beyond.at(it).wet > CROSSED)
            }));
        }
        let street = |cell: Cell| match index(cell) {
            Some(at) => {
                let cover = self.basis.cover[at];
                cover.is_street().then_some(cover)
            }
            None => is_out(cell),
        };
        let water = |at: Vec2| {
            if self.is_beyond(at) {
                self.beyond.at(at).water
            } else {
                self.between(&self.levels, at)
            }
        };
        let site = Site {
            street: &street,
            ground: &|at| self.height(at),
            water: &water,
        };
        Bridges::over(&cells, &site)
    }

    /// In cells, to the east and to the south.
    pub fn size(&self) -> (usize, usize) {
        self.basis.size
    }

    /// How many steps there are to the east and to the south.
    pub fn steps(&self) -> (usize, usize) {
        (self.basis.size.0 * FINE + 1, self.basis.size.1 * FINE + 1)
    }

    pub fn covers(&self) -> &[Cover] {
        &self.basis.cover
    }

    /// The lowest and the highest ground.
    pub fn ends(&self) -> (f32, f32) {
        self.ends
    }

    /// What water mirrors, for each step four bytes: how wet it is, two for how high between
    /// both ends, and how much forest is there.
    pub fn relief(&self) -> Vec<u8> {
        let (low, high) = self.ends;
        let scale = 65535.0 / (high - low).max(1e-6);
        let (columns, _) = self.steps();
        let steps = self.heights.iter().zip(&self.wet).enumerate();
        let bytes = steps.flat_map(|(at, (height, wet))| {
            let [up, rest] = (((height - low) * scale).round() as u16).to_be_bytes();
            let (column, row) = Basis::place(at % columns, at / columns);
            let forest = self.basis.share_of(Cover::Forest, column, row);
            [(wet * 255.0) as u8, up, rest, (forest * 255.0) as u8]
        });
        bytes.collect()
    }

    fn step(&self, column: usize, row: usize) -> usize {
        let (columns, rows) = self.steps();
        row.min(rows - 1) * columns + column.min(columns - 1)
    }

    /// Where a step of the ground is. Those off the map are at its edge.
    pub fn point(&self, column: usize, row: usize) -> Vec3 {
        let z = self.heights[self.step(column, row)];
        self.place(column, row).extend(z)
    }

    /// The same for the water.
    pub fn water(&self, column: usize, row: usize) -> Vec3 {
        let z = self.levels[self.step(column, row)];
        self.place(column, row).extend(z)
    }

    pub fn wet(&self, column: usize, row: usize) -> f32 {
        self.wet[self.step(column, row)]
    }

    fn place(&self, column: usize, row: usize) -> Vec2 {
        let (columns, rows) = self.steps();
        let along = |step: usize, last: usize| step.min(last - 1) as f32 / FINE as f32 - 0.5;
        Vec2::new(along(column, columns), -along(row, rows))
    }

    /// The nearest place that is on the map.
    pub fn nearest(&self, at: Vec2) -> Vec2 {
        let (width, height) = self.basis.size;
        Vec2::new(
            at.x.clamp(-0.5, width as f32 - 0.5),
            at.y.clamp(0.5 - height as f32, 0.5),
        )
    }

    /// The column and row of the cell at some place.
    pub fn cell_at(&self, at: Vec2) -> Option<(usize, usize)> {
        let (width, height) = self.basis.size;
        let (column, row) = ((at.x + 0.5).floor(), (0.5 - at.y).floor());
        let is_on = column >= 0.0 && row >= 0.0 && column < width as f32 && row < height as f32;
        is_on.then_some((column as usize, row as usize))
    }

    fn is_beyond(&self, at: Vec2) -> bool {
        self.nearest(at) != at
    }

    /// How high the ground is, exactly as it is drawn from nearby.
    pub fn height(&self, at: Vec2) -> f32 {
        if self.is_beyond(at) {
            return self.beyond.at(at).ground;
        }
        self.between(&self.heights, at)
    }

    /// How high things stand and drive there: on the ground, or on a bridge.
    pub fn floor(&self, at: Vec2) -> f32 {
        let deck = self.bridges.height(at);
        deck.unwrap_or_else(|| self.height(at))
    }

    /// How high what one sees there is, which is a bridge or the water where there is some.
    pub fn top(&self, at: Vec2) -> f32 {
        if let Some(deck) = self.bridges.height(at) {
            return deck;
        }
        if self.is_beyond(at) {
            let wild = self.beyond.at(at);
            let is_wet = wild.wet >= SHORE;
            return wild.ground.max(if is_wet { wild.water } else { f32::MIN });
        }
        let ground = self.height(at);
        if self.between(&self.wet, at) < SHORE {
            return ground;
        }
        ground.max(self.between(&self.levels, at))
    }

    fn between(&self, all: &[f32], at: Vec2) -> f32 {
        let at = self.nearest(at);
        let (x, y) = ((at.x + 0.5) * FINE as f32, (0.5 - at.y) * FINE as f32);
        let (column, row) = (x.floor() as usize, y.floor() as usize);
        let (x, y) = (x - x.floor(), y - y.floor());
        let z = |right: usize, down: usize| all[self.step(column + right, row + down)];
        // Each square is two triangles, which meet from its lower left to its upper right.
        if x + y <= 1.0 {
            z(0, 0) + (z(1, 0) - z(0, 0)) * x + (z(0, 1) - z(0, 0)) * y
        } else {
            z(1, 1) + (z(0, 1) - z(1, 1)) * (1.0 - x) + (z(1, 0) - z(1, 1)) * (1.0 - y)
        }
    }

    /// The columns and rows of cells at the edge from where a street leaves the map, each
    /// with the way there.
    pub fn exits(&self) -> Vec<((i32, i32), (i32, i32))> {
        let (width, height) = (self.basis.size.0 as i32, self.basis.size.1 as i32);
        let is_street = |x: i32, y: i32| {
            let is_on = x >= 0 && y >= 0 && x < width && y < height;
            is_on && self.basis.cover[(y * width + x) as usize].is_street()
        };
        let rows = (0..height).flat_map(|y| [((0, y), (-1, 0)), ((width - 1, y), (1, 0))]);
        let columns = (0..width).flat_map(|x| [((x, 0), (0, -1)), ((x, height - 1), (0, 1))]);
        // A street along the edge does not lead anywhere else.
        let leaves = |&((x, y), (dx, dy)): &((i32, i32), (i32, i32))| {
            is_street(x, y) && is_street(x - dx, y - dy)
        };
        rows.chain(columns).filter(leaves).collect()
    }

    /// Where a line first meets the ground or the water, also beyond the map but not far from
    /// it. `way` is as long as 1.
    pub fn hit(&self, from: Vec3, way: Vec3) -> Option<Vec3> {
        const STEP: f32 = 0.1;
        let above = |at: Vec3| at.z - self.top(at.truncate());
        // Only the part of the line between the highest place and the lowest. No camera is
        // farther from the map than this.
        let (width, height) = (self.basis.size.0 as f32, self.basis.size.1 as f32);
        let far = 1.7 * width.max(height);
        let low = Vec3::new(-far, -height - far, self.ends.0 - 0.01);
        let high = Vec3::new(width + far, far, self.ends.1.max(self.bridges.top) + DEPTH);
        let (mut start, mut end) = (0.0_f32, f32::INFINITY);
        for axis in 0..3 {
            if way[axis].abs() < 1e-9 {
                if from[axis] < low[axis] || from[axis] > high[axis] {
                    return None;
                }
                continue;
            }
            let ends = [low, high].map(|it| (it[axis] - from[axis]) / way[axis]);
            start = start.max(ends[0].min(ends[1]));
            end = end.min(ends[0].max(ends[1]));
        }
        if start > end {
            return None;
        }
        if above(from + way * start) < 0.0 {
            return None;
        }
        let mut last = start;
        while last < end {
            // Far away, a step may be longer, as nobody can tell.
            let next = (last + STEP.max(last * 0.002)).min(end);
            if above(from + way * next) <= 0.0 {
                let (mut out, mut inside) = (last, next);
                for _ in 0..20 {
                    let middle = f32::midpoint(out, inside);
                    if above(from + way * middle) > 0.0 {
                        out = middle;
                    } else {
                        inside = middle;
                    }
                }
                return Some(from + way * inside);
            }
            last = next;
        }
        None
    }
}

/// The cells with something that needs level ground.
fn built(city: &City) -> impl Iterator<Item = usize> {
    let lots = city.buildings().on_lots().keys().copied();
    let services = city.services().list().iter().map(|it| it.cell);
    let plants = city.utilities().list().iter().map(|it| it.cell);
    let depots = city.transit().fleet().depots().values().map(|it| it.cell);
    let parks = city.parks().list().map(|(cell, _)| cell);
    let hotels = city.hotels().list().map(|(cell, _)| cell);
    lots.chain(services)
        .chain(plants)
        .chain(depots)
        .chain(parks)
        .chain(hotels)
        .chain(city.stadium().map(|it| it.cell()))
        .chain(city.training().college().map(|it| it.cell))
        .chain(city.libraries().list().map(|it| it.0))
        .chain(city.shelters().list().map(|it| it.0))
        .chain(city.funerals().list().map(|it| it.0))
        .chain(city.heating().plants())
}

/// Goes through `b` and `c`, whose neighbors are `a` and `d`, without a bend.
fn curve([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let (rise, bend) = (c - a, 2.0 * a - 5.0 * b + 4.0 * c - d);
    b + 0.5 * t * (rise + t * (bend + t * (3.0 * (b - c) + d - a)))
}

impl Basis {
    /// Only what nature made.
    fn natural_of(city: &City, exaggeration: f32) -> Self {
        let mut basis = Self::of(city, exaggeration);
        for (cell, cover) in basis.cover.iter_mut().enumerate() {
            *cover = Cover::of(city.biome(cell));
        }
        basis.crossed.fill(false);
        basis
    }

    fn of(city: &City, exaggeration: f32) -> Self {
        let terrain = city.world.terrain();
        let lowest = terrain.elevation.iter().copied().fold(f64::MAX, f64::min);
        let up = |it: &f64| ((it - lowest) / terrain.meters_per_cell) as f32 * exaggeration;
        let cover = |cell: usize| match city.roads().cells()[cell] {
            Some(RoadKind::Local) => Cover::Local,
            Some(RoadKind::Collector) => Cover::Collector,
            Some(RoadKind::Arterial) => Cover::Arterial,
            None => Cover::of(city.biome(cell)),
        };
        let mut cover: Vec<_> = (0..terrain.grid.len()).map(cover).collect();
        for cell in built(city) {
            cover[cell] = Cover::Lot;
        }
        let crossed = cover.iter().enumerate();
        let crossed = crossed.map(|(cell, it)| it.is_street() && city.biome(cell) == Biome::Water);
        Self {
            crossed: crossed.collect(),
            size: (terrain.grid.width, terrain.grid.height),
            elevation: terrain.elevation.iter().map(up).collect(),
            cover,
        }
    }

    /// The cell at some column and row, or the nearest one on the map.
    fn cell(&self, column: isize, row: isize) -> usize {
        let on = |at: isize, size: usize| at.clamp(0, size as isize - 1) as usize;
        on(row, self.size.1) * self.size.0 + on(column, self.size.0)
    }

    /// The column and row where a step is. Those of a cell are at its middle.
    fn place(column: usize, row: usize) -> (f32, f32) {
        let place = |step: usize| step as f32 / FINE as f32 - 0.5;
        (place(column), place(row))
    }

    /// The cell whose middle is at or before a place, and how far the place is from there to
    /// the next one.
    fn before(at: f32) -> (isize, f32) {
        (at.floor() as isize, at - at.floor())
    }

    /// The cells that a step belongs to: one, or up to four at their corner.
    fn around(&self, column: usize, row: usize) -> impl Iterator<Item = usize> {
        let sides = |step: usize, size: usize| {
            let at = step / FINE;
            let first = if step.is_multiple_of(FINE) {
                at.saturating_sub(1)
            } else {
                at
            };
            first..=at.min(size - 1)
        };
        let (width, height) = self.size;
        let columns = sides(column, width);
        sides(row, height).flat_map(move |row| columns.clone().map(move |it| row * width + it))
    }

    /// How high the ground is at a column and row, and between them.
    pub fn natural(&self, column: f32, row: f32) -> f32 {
        let ((x, right), (y, down)) = (Self::before(column), Self::before(row));
        let across = [-1, 0, 1, 2].map(|dy| {
            let four = [-1, 0, 1, 2].map(|dx| self.elevation[self.cell(x + dx, y + dy)]);
            curve(four, right)
        });
        curve(across, down)
    }

    fn height(&self, column: usize, row: usize) -> f32 {
        let built = self.around(column, row);
        let built = built.filter(|&cell| self.cover[cell] == Cover::Lot);
        let (count, sum) = built.fold((0, 0.0), |(count, sum), cell| {
            (count + 1, sum + self.elevation[cell])
        });
        if count > 0 {
            // Neighbors meet halfway.
            sum / count as f32
        } else {
            let (column, row) = Self::place(column, row);
            self.natural(column, row)
        }
    }

    fn wetness(&self, column: usize, row: usize) -> f32 {
        if self.around(column, row).any(|it| self.is_dry(it)) {
            return 0.0;
        }
        let (column, row) = Self::place(column, row);
        self.water_share(column, row)
    }

    /// From 0 to 1, how much of the ground around has some cover.
    pub fn share_of(&self, cover: Cover, column: f32, row: f32) -> f32 {
        let ((x, right), (y, down)) = (Self::before(column), Self::before(row));
        let has = |dx, dy| f32::from(self.cover[self.cell(x + dx, y + dy)] == cover);
        let row = |dy| has(0, dy) * (1.0 - right) + has(1, dy) * right;
        row(0) * (1.0 - down) + row(1) * down
    }

    /// The same for water, without corners where cells meet aslant.
    pub fn water_share(&self, column: f32, row: f32) -> f32 {
        let near = |at: f32| {
            let middle = at.round();
            let off = at - middle;
            let far = |off: f32| 0.5 * (0.5 + off) * (0.5 + off);
            (middle as isize, [far(-off), 0.75 - off * off, far(off)])
        };
        let ((x, across), (y, down)) = (near(column), near(row));
        let mut share = 0.0;
        for (dy, down) in (-1..).zip(down) {
            for (dx, across) in (-1..).zip(across) {
                if self.has_water(self.cell(x + dx, y + dy)) {
                    share += across * down;
                }
            }
        }
        // Banks are where they would be without this, but steeper.
        ((share - SHORE) * 1.8 + SHORE).clamp(0.0, 1.0)
    }

    /// Also below bridges.
    fn has_water(&self, cell: usize) -> bool {
        self.cover[cell] == Cover::Water || self.crossed[cell]
    }

    /// Whether water must stay away.
    fn is_dry(&self, cell: usize) -> bool {
        !self.crossed[cell]
            && !matches!(
                self.cover[cell],
                Cover::Grass | Cover::Forest | Cover::Rock | Cover::Water
            )
    }

    /// How high water is, from the cells nearby that have some.
    pub fn level(&self, column: f32, row: f32) -> f32 {
        let ((x, right), (y, down)) = (Self::before(column), Self::before(row));
        let (mut sum, mut weights) = (0.0, 0.0);
        for dy in -1..=2 {
            for dx in -1..=2 {
                let cell = self.cell(x + dx, y + dy);
                if self.has_water(cell) {
                    let away = Vec2::new(dx as f32 - right, dy as f32 - down);
                    let weight = 1.0 / (away.length_squared() + 0.05);
                    sum += self.elevation[cell] * weight;
                    weights += weight;
                }
            }
        }
        if weights > 0.0 {
            sum / weights
        } else {
            // Under the ground.
            self.natural(column, row) - 1.0
        }
    }
}

/// Hills for tests.
#[cfg(test)]
pub fn tests_land(width: usize, height: usize) -> Land {
    tests::land(width, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::on_ground;

    fn made(basis: Basis) -> Land {
        let beyond = Rc::new(Beyond::of(basis.clone()));
        Land::from(basis, beyond)
    }

    pub fn land(width: usize, height: usize) -> Land {
        made(basis((width, height), hills, Cover::Grass))
    }

    fn basis(size: (usize, usize), up: impl Fn(usize, usize) -> f32, cover: Cover) -> Basis {
        let cells = (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y)));
        Basis {
            size,
            elevation: cells.map(|(x, y)| up(x, y)).collect(),
            cover: vec![cover; size.0 * size.1],
            crossed: vec![false; size.0 * size.1],
        }
    }

    fn hills(x: usize, y: usize) -> f32 {
        (x as f32 * 0.7).sin() * 0.8 + (y as f32 * 0.4).cos() * 1.1 + 2.0
    }

    #[test]
    fn cells_keep_their_height() {
        let basis = basis((13, 9), hills, Cover::Grass);
        let land = made(basis.clone());
        for y in 0..9 {
            for x in 0..13 {
                let height = land.height(on_ground(x as f64, y as f64));
                assert!((height - basis.elevation[y * 13 + x]).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn what_is_built_stands_level() {
        let mut basis = basis((13, 9), hills, Cover::Grass);
        let cell = 4 * 13 + 6;
        basis.cover[cell] = Cover::Lot;
        let up = basis.elevation[cell];
        let land = made(basis);
        for (dx, dy) in [
            (0.0, 0.0),
            (0.5, 0.5),
            (-0.5, 0.2),
            (0.31, -0.5),
            (-0.4, 0.44),
        ] {
            let height = land.height(on_ground(6.0 + dx, 4.0 + dy));
            assert!((height - up).abs() < 1e-5, "{dx} {dy}");
        }
    }

    #[test]
    fn rivers_flow_below_bridges() {
        // A street from west to east over a river, which also leaves the map.
        let mut basis = basis((12, 9), |_, _| 1.0, Cover::Grass);
        for row in 0..9 {
            for column in [4, 5, 11] {
                basis.cover[row * 12 + column] = Cover::Water;
            }
        }
        let (dry, mut crossed) = (made(basis.clone()), basis);
        for column in 0..12 {
            let cell = 4 * 12 + column;
            crossed.crossed[cell] = crossed.cover[cell] == Cover::Water;
            crossed.cover[cell] = Cover::Collector;
        }
        let beyond = Rc::clone(&dry.beyond);
        let land = Land::from(crossed, beyond);
        let middle = on_ground(4.5, 4.0);
        assert!(land.between(&land.wet, middle) > 0.9);
        assert_eq!(land.height(middle), dry.height(middle));
        let level = land.between(&land.levels, middle);
        assert!(land.floor(middle) > level + 0.05);
        assert_eq!(land.top(middle), land.floor(middle));
        // Beside the deck one sees the water.
        assert!(land.top(on_ground(4.5, 4.49)) < level + 1e-4);
        // On land, the street lies on the ground.
        let street = on_ground(2.0, 4.0);
        assert_eq!(land.floor(street), land.height(street));
        assert_eq!(land.wet(2 * FINE + 2, 4 * FINE + 2), 0.0);
        // The river at the edge goes on outside, and so does the bridge.
        let outside = on_ground(11.8, 4.0);
        assert!(land.floor(outside) > land.beyond.at(outside).water + 0.03);
        // One points at the bridge, not at the river below it.
        let eye = middle.extend(9.0) + Vec3::new(0.0, -6.0, 0.0);
        let hit = land.hit(eye, (middle.extend(land.floor(middle)) - eye).normalize());
        assert!((hit.expect("the deck") - middle.extend(land.floor(middle))).length() < 0.02);
    }

    #[test]
    fn rivers_have_no_corners() {
        // One that runs aslant, cell by cell.
        let mut basis = basis((20, 20), |_, _| 0.0, Cover::Grass);
        for at in 1..19 {
            basis.cover[at * 20 + at] = Cover::Water;
            basis.cover[at * 20 + at + 1] = Cover::Water;
        }
        let land = made(basis);
        // How wide it is, across its way, all along it.
        let widths = (0..40).map(|step| {
            let middle = Vec2::splat(6.0 + step as f32 / 5.0) + Vec2::new(0.5, 0.0);
            let wet = (-200..200).filter(|it| {
                let at = middle + Vec2::new(1.0, -1.0) * (*it as f32 / 100.0);
                land.between(&land.wet, Vec2::new(at.x, -at.y)) >= SHORE
            });
            wet.count() as f32 / 100.0 * std::f32::consts::SQRT_2
        });
        let widths: Vec<_> = widths.collect();
        let (narrow, wide) = widths.iter().fold((f32::MAX, 0.0_f32), |(low, high), &it| {
            (low.min(it), high.max(it))
        });
        assert!(narrow > 1.0 && wide - narrow < 0.25, "{narrow} {wide}");
    }

    #[test]
    fn a_single_wet_cell_is_a_pond() {
        let mut basis = basis((9, 9), |_, _| 0.0, Cover::Grass);
        basis.cover[4 * 9 + 4] = Cover::Water;
        let land = made(basis);
        assert!(land.wet(4 * FINE + 2, 4 * FINE + 2) > SHORE);
        assert_eq!(land.wet(2 * FINE + 2, 4 * FINE + 2), 0.0);
    }

    #[test]
    fn the_card_knows_heights_well() {
        let land = land(12, 9);
        let (low, high) = land.ends();
        let relief = land.relief();
        assert_eq!(relief.len(), land.heights.len() * 4);
        for (bytes, height) in relief.chunks(4).zip(&land.heights) {
            let share = (f32::from(bytes[1]) * 256.0 + f32::from(bytes[2])) / 65535.0;
            assert!((low + share * (high - low) - height).abs() < 1e-3);
        }
    }

    #[test]
    fn water_lies_in_its_bed_and_stays_off_streets() {
        let mut basis = basis((9, 9), |_, _| 1.0, Cover::Grass);
        for row in 0..9 {
            basis.cover[row * 9 + 4] = Cover::Water;
        }
        basis.cover[4 * 9 + 5] = Cover::Local;
        let land = made(basis);
        let middle = (4 * FINE + 2, 2 * FINE + 2);
        assert!(land.water(middle.0, middle.1).z > land.point(middle.0, middle.1).z);
        let meadow = (FINE, FINE);
        assert!(land.water(meadow.0, meadow.1).z < land.point(meadow.0, meadow.1).z);
        for column in 5 * FINE..=6 * FINE {
            assert_eq!(land.wet(column, 4 * FINE + 2), 0.0);
        }
    }

    #[test]
    fn lines_meet_the_ground_that_is_drawn() {
        let land = made(basis((20, 15), hills, Cover::Grass));
        for turn in 0..16 {
            for tilt in [0.25_f32, 0.7, 1.5] {
                let turn = turn as f32 / 16.0 * std::f32::consts::TAU;
                let way = Vec3::new(
                    turn.cos() * tilt.cos(),
                    turn.sin() * tilt.cos(),
                    -tilt.sin(),
                );
                let aim = Vec2::new(9.3, -7.1);
                let aim = aim.extend(land.height(aim));
                let from = aim - way * 30.0;
                if from.z < land.height(from.truncate()) {
                    continue;
                }
                let hit = land.hit(from, way).expect("there is ground");
                let above = hit.z - land.height(hit.truncate());
                assert!(above.abs() < 1e-3, "{above}");
                // A hill may be in front of it.
                assert!((hit - aim).dot(way) < 1e-3, "{hit} {aim}");
            }
        }
        let sky = Vec3::new(0.6, 0.0, 0.8);
        assert_eq!(land.hit(Vec3::new(3.0, -3.0, 9.0), sky), None);
        let beside = Vec3::new(-10.0, 4.0, 12.0);
        let hit = land.hit(beside, Vec3::new(-0.6, 0.0, -0.8));
        let hit = hit.expect("there is land beyond the map").truncate();
        assert_eq!(land.cell_at(hit), None);
    }

    #[test]
    fn places_belong_to_their_cells() {
        let land = made(basis((7, 5), hills, Cover::Grass));
        assert_eq!(land.cell_at(on_ground(6.4, 4.4)), Some((6, 4)));
        assert_eq!(land.cell_at(on_ground(-0.4, 0.0)), Some((0, 0)));
        assert_eq!(land.cell_at(on_ground(6.6, 1.0)), None);
        assert_eq!(land.cell_at(on_ground(1.0, -0.6)), None);
    }

    #[test]
    fn the_foot_of_a_cliff_can_be_hit() {
        // The curve of the ground goes below the lowest cell there.
        let land = made(basis(
            (12, 8),
            |x, _| if x < 6 { 0.0 } else { 20.0 },
            Cover::Grass,
        ));
        for step in 0..60 {
            let at = on_ground(f64::from(step) * 0.1, 4.0);
            let hit = land
                .hit(at.extend(30.0), Vec3::NEG_Z)
                .expect("there is ground");
            assert!((hit.z - land.height(at)).abs() < 1e-3, "{hit}");
        }
    }

    #[test]
    fn streets_leave_the_map_only_straight_on() {
        let mut basis = basis((9, 7), hills, Cover::Grass);
        for x in 0..9 {
            // Along the northern edge, and from side to side.
            basis.cover[x] = Cover::Local;
            basis.cover[3 * 9 + x] = Cover::Arterial;
        }
        let land = made(basis);
        let exits = [
            ((0, 0), (-1, 0)),
            ((8, 0), (1, 0)),
            ((0, 3), (-1, 0)),
            ((8, 3), (1, 0)),
        ];
        assert_eq!(land.exits(), exits);
    }
}
