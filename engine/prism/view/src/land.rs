//! The ground as it is drawn: heights between the middles of cells, pads and water.

use glam::{Vec2, Vec3};
use prism_city::city::City;
use prism_city::roads::RoadKind;
use prism_domain::world::types::Biome;

/// How many steps of the ground a cell is wide. Even, so that one is at its middle.
pub const FINE: usize = 4;
/// How much deeper the bed of a river is than its banks, in cells.
const DEPTH: f32 = 0.12;
/// How far below the banks its water is.
const DRAFT: f32 = 0.02;
/// From which wetness on one sees water, about the same as in the shader.
const SHORE: f32 = 0.45;

/// What covers a cell, as the graphics card knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// All that it is made from, to see whether it is still the same.
#[derive(Clone, Debug, PartialEq)]
struct Basis {
    size: (usize, usize),
    /// In cells above the lowest one.
    elevation: Vec<f32>,
    cover: Vec<Cover>,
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
}

impl Land {
    /// The heights are true to scale, times `exaggeration`.
    pub fn of(city: &City, exaggeration: f32) -> Self {
        Self::from(Basis::of(city, exaggeration))
    }

    /// The ground of the city now, or `None` if it is still this one.
    pub fn renewed(&self, city: &City, exaggeration: f32) -> Option<Self> {
        let basis = Basis::of(city, exaggeration);
        (basis != self.basis).then(|| Self::from(basis))
    }

    fn from(basis: Basis) -> Self {
        let (columns, rows) = (basis.size.0 * FINE + 1, basis.size.1 * FINE + 1);
        let mut land = Self {
            heights: Vec::with_capacity(columns * rows),
            levels: Vec::with_capacity(columns * rows),
            wet: Vec::with_capacity(columns * rows),
            ends: (0.0, 0.0),
            basis,
        };
        for row in 0..rows {
            for column in 0..columns {
                let wet = land.basis.wetness(column, row);
                let level = land.basis.level(column, row);
                let ground = land.basis.height(column, row);
                land.wet.push(wet);
                land.levels.push(level - DRAFT);
                land.heights.push(ground - DEPTH * wet);
            }
        }
        let heights = || land.heights.iter().copied();
        land.ends = (
            heights().fold(f32::INFINITY, f32::min),
            heights().fold(f32::NEG_INFINITY, f32::max),
        );
        land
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

    pub fn wetness(&self) -> &[f32] {
        &self.wet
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

    /// How high the ground is, exactly as it is drawn from nearby.
    pub fn height(&self, at: Vec2) -> f32 {
        self.between(&self.heights, at)
    }

    /// How high what one sees there is, which is the water where there is some.
    pub fn top(&self, at: Vec2) -> f32 {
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

    pub fn highest(&self) -> f32 {
        self.ends.1
    }

    /// Where a line first meets the ground or the water. `way` is as long as 1.
    pub fn hit(&self, from: Vec3, way: Vec3) -> Option<Vec3> {
        const STEP: f32 = 0.1;
        let above = |at: Vec3| at.z - self.top(at.truncate());
        // Only the part of the line over the map, between its highest point and its lowest.
        let (width, height) = self.basis.size;
        let low = Vec3::new(-0.5, 0.5 - height as f32, self.ends.0 - 0.01);
        let high = Vec3::new(width as f32 - 0.5, 0.5, self.highest() + DEPTH);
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
            // The map is cut off there, unless the line starts under the ground.
            return (start > 0.0).then(|| from + way * start);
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
}

/// Goes through `b` and `c`, whose neighbors are `a` and `d`, without a bend.
fn curve([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let (rise, bend) = (c - a, 2.0 * a - 5.0 * b + 4.0 * c - d);
    b + 0.5 * t * (rise + t * (bend + t * (3.0 * (b - c) + d - a)))
}

impl Basis {
    fn of(city: &City, exaggeration: f32) -> Self {
        let terrain = city.world.terrain();
        let lowest = terrain.elevation.iter().copied().fold(f64::MAX, f64::min);
        let up = |it: &f64| ((it - lowest) / terrain.meters_per_cell) as f32 * exaggeration;
        let cover = |cell: usize| match (city.roads().cells()[cell], city.biome(cell)) {
            (Some(RoadKind::Local), _) => Cover::Local,
            (Some(RoadKind::Collector), _) => Cover::Collector,
            (Some(RoadKind::Arterial), _) => Cover::Arterial,
            (None, Biome::Grass) => Cover::Grass,
            (None, Biome::Forest) => Cover::Forest,
            (None, Biome::Rock) => Cover::Rock,
            (None, Biome::Water) => Cover::Water,
        };
        let mut cover: Vec<_> = (0..terrain.grid.len()).map(cover).collect();
        for cell in built(city) {
            cover[cell] = Cover::Lot;
        }
        Self {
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

    /// The cell whose middle is at or before a step, and how far the step is from there to
    /// the next one.
    fn before(step: usize) -> (isize, f32) {
        let from_middle = step as isize - FINE as isize / 2;
        let cell = from_middle.div_euclid(FINE as isize);
        let rest = from_middle.rem_euclid(FINE as isize);
        (cell, rest as f32 / FINE as f32)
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

    fn natural(&self, column: usize, row: usize) -> f32 {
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
            self.natural(column, row)
        }
    }

    fn wetness(&self, column: usize, row: usize) -> f32 {
        if self.around(column, row).any(|it| self.is_dry(it)) {
            return 0.0;
        }
        let ((x, right), (y, down)) = (Self::before(column), Self::before(row));
        let wet = |dx, dy| f32::from(self.cover[self.cell(x + dx, y + dy)] == Cover::Water);
        let row = |dy| wet(0, dy) * (1.0 - right) + wet(1, dy) * right;
        row(0) * (1.0 - down) + row(1) * down
    }

    /// Whether water must stay away.
    fn is_dry(&self, cell: usize) -> bool {
        !matches!(
            self.cover[cell],
            Cover::Grass | Cover::Forest | Cover::Rock | Cover::Water
        )
    }

    /// How high water is, from the cells nearby that have some.
    fn level(&self, column: usize, row: usize) -> f32 {
        let ((x, right), (y, down)) = (Self::before(column), Self::before(row));
        let (mut sum, mut weights) = (0.0, 0.0);
        for dy in -1..=2 {
            for dx in -1..=2 {
                let cell = self.cell(x + dx, y + dy);
                if self.cover[cell] == Cover::Water {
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

    pub fn land(width: usize, height: usize) -> Land {
        Land::from(basis((width, height), hills, Cover::Grass))
    }

    fn basis(size: (usize, usize), up: impl Fn(usize, usize) -> f32, cover: Cover) -> Basis {
        let cells = (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y)));
        Basis {
            size,
            elevation: cells.map(|(x, y)| up(x, y)).collect(),
            cover: vec![cover; size.0 * size.1],
        }
    }

    fn hills(x: usize, y: usize) -> f32 {
        (x as f32 * 0.7).sin() * 0.8 + (y as f32 * 0.4).cos() * 1.1 + 2.0
    }

    #[test]
    fn cells_keep_their_height() {
        let basis = basis((13, 9), hills, Cover::Grass);
        let land = Land::from(basis.clone());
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
        let land = Land::from(basis);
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
    fn water_lies_in_its_bed_and_stays_off_streets() {
        let mut basis = basis((9, 9), |_, _| 1.0, Cover::Grass);
        for row in 0..9 {
            basis.cover[row * 9 + 4] = Cover::Water;
        }
        basis.cover[4 * 9 + 5] = Cover::Local;
        let land = Land::from(basis);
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
        let land = Land::from(basis((20, 15), hills, Cover::Grass));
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
                let hit = land.hit(aim - way * 30.0, way).expect("it is over the map");
                let above = hit.z - land.height(hit.truncate());
                let is_at_edge = land.nearest(hit.truncate() * 1.001) != hit.truncate() * 1.001;
                assert!(above.abs() < 1e-3 || is_at_edge && above < 0.0);
                // A hill may be in front of it.
                assert!((hit - aim).dot(way) < 1e-3, "{hit} {aim}");
            }
        }
        let sky = Vec3::new(0.6, 0.0, 0.8);
        assert_eq!(land.hit(Vec3::new(3.0, -3.0, 9.0), sky), None);
        let beside = Vec3::new(-40.0, 30.0, 9.0);
        assert_eq!(land.hit(beside, Vec3::new(-0.6, 0.0, -0.8)), None);
    }

    #[test]
    fn places_belong_to_their_cells() {
        let land = Land::from(basis((7, 5), hills, Cover::Grass));
        assert_eq!(land.cell_at(on_ground(6.4, 4.4)), Some((6, 4)));
        assert_eq!(land.cell_at(on_ground(-0.4, 0.0)), Some((0, 0)));
        assert_eq!(land.cell_at(on_ground(6.6, 1.0)), None);
        assert_eq!(land.cell_at(on_ground(1.0, -0.6)), None);
    }

    #[test]
    fn the_foot_of_a_cliff_can_be_hit() {
        // The curve of the ground goes below the lowest cell there.
        let land = Land::from(basis(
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
}
