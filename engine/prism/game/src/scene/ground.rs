//! The land and the water.

use prism_city::city::City;
use prism_domain::world::types::Biome;

use super::art::{Kind, Picture, Sheet};
use super::camera::{Lay, Point, TILE_HEIGHT, TILE_WIDTH};
use super::drawing::{Drawing, Outline, Stroke, rgb, see_through, solid, stroke};
use super::look;
use super::mesh::Kept;
use super::sprites::{Sprite, Stand};
use super::view::Bounds;

/// In cells.
const CHUNK: usize = 16;

/// A picture on the ground, with the color that its own is multiplied with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub picture: Picture,
    pub at: Point,
    pub tint: u32,
    /// To the side, and up.
    pub is_mirrored: [bool; 2],
}

/// A part of the map that is drawn as a whole or not at all.
#[derive(Clone, Debug, PartialEq)]
pub struct Chunk {
    pub bounds: Bounds,
    pub tiles: Vec<Tile>,
    /// Water and rock on top of all tiles, which would reach over their edges.
    pub patches: Vec<Tile>,
    /// Shores and rough land, on top of the tiles.
    pub surface: Kept,
    /// Only seen from close by.
    pub waves: Kept,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ground {
    /// Below all tiles.
    pub base: Kept,
    pub chunks: Vec<Chunk>,
}

/// The way to a neighbor and the corners of the edge to it, from the middle of a cell.
const EDGES: [((isize, isize), [Point; 2]); 4] = {
    const TOP: Point = Point::new(0.5, -0.5);
    const BOTTOM: Point = Point::new(-0.5, 0.5);
    const RIGHT: Point = Point::new(0.5, 0.5);
    const LEFT: Point = Point::new(-0.5, -0.5);
    [
        ((1, 0), [TOP, RIGHT]),
        ((0, 1), [RIGHT, BOTTOM]),
        ((-1, 0), [BOTTOM, LEFT]),
        ((0, -1), [LEFT, TOP]),
    ]
};

const NEAR: [(isize, isize); 4] = [(-1, 0), (0, -1), (1, 0), (0, 1)];
const NEXT: [(isize, isize); 8] = [
    (-2, 0),
    (-1, -1),
    (0, -2),
    (1, -1),
    (2, 0),
    (1, 1),
    (0, 2),
    (-1, 1),
];

struct Land {
    lay: Lay,
    heights: Vec<f64>,
    is_water: Vec<bool>,
}

impl Land {
    fn of(city: &City, lay: Lay) -> Self {
        let cells = 0..lay.width * lay.height;
        Self {
            lay,
            heights: city.heights(),
            is_water: cells.map(|it| city.biome(it) == Biome::Water).collect(),
        }
    }

    fn beside(&self, cell: usize, (dx, dy): (isize, isize)) -> Option<usize> {
        let (x, y) = (cell % self.lay.width, cell / self.lay.width);
        let x = x.checked_add_signed(dx).filter(|&x| x < self.lay.width)?;
        let y = y.checked_add_signed(dy).filter(|&y| y < self.lay.height)?;
        Some(y * self.lay.width + x)
    }

    /// 2 for water next to land, 1 for water one cell farther out, or else 0.
    fn coast(&self, cell: usize) -> f64 {
        let has_land = |steps: &[(isize, isize)]| {
            let mut cells = steps.iter().filter_map(|&step| self.beside(cell, step));
            cells.any(|cell| !self.is_water[cell])
        };
        if has_land(&NEAR) {
            2.0
        } else if has_land(&NEXT) {
            1.0
        } else {
            0.0
        }
    }

    /// Slopes to the south east are darker, and so is deep water.
    fn tint(&self, cell: usize) -> u32 {
        let height = self.heights[cell];
        if self.is_water[cell] {
            let shallow = ((height - 0.15) / 0.17).clamp(0.0, 1.0);
            let coast = self.coast(cell);
            return rgb(
                116.0 + 59.0 * shallow + 10.0 * coast,
                161.0 + 60.0 * shallow + 9.0 * coast,
                205.0 + 33.0 * shallow + 4.0 * coast,
            );
        }
        let beside = |step| self.heights[self.beside(cell, step).unwrap_or(cell)];
        let slope = beside((1, 0)) + beside((0, 1)) - 2.0 * height;
        let light = (0.89 + height * 0.14 - slope * 0.65).clamp(0.69, 1.0);
        rgb(255.0 * light, 250.0 * light, 235.0 * light)
    }

    fn rectangle(&self, left: f64, top: f64, right: f64, bottom: f64) -> [Point; 4] {
        let corners = [(left, top), (right, top), (right, bottom), (left, bottom)];
        corners.map(|(x, y)| self.lay.logical(Point::new(x, y)))
    }

    /// The soil, and the water without gaps between its tiles.
    fn base(&self) -> Drawing {
        let mut base = Drawing::default();
        let (width, height) = (self.lay.width as f64, self.lay.height as f64);
        let all = self.rectangle(-0.5, -0.5, width - 0.5, height - 0.5);
        base.polygon(&all, solid(0x78_8565));
        for (y, row) in self.is_water.chunks(self.lay.width).enumerate() {
            let mut x = 0;
            for run in row.chunk_by(|a, b| a == b) {
                let (start, y) = (x as f64, y as f64);
                x += run.len();
                if run[0] {
                    let end = x as f64;
                    let water = self.rectangle(start - 0.5, y - 0.5, end - 0.5, y + 0.5);
                    base.polygon(&water, solid(0x35_6282));
                }
            }
        }
        base
    }

    /// A meadow below water or rock, which does not cover all of its cell there.
    fn below(&self, cell: usize, sprite: &Sprite, stand: Stand) -> Option<Tile> {
        let near = NEAR.iter().chain(&NEXT);
        let mut near = near.filter_map(|&step| self.beside(cell, step));
        let near = near.find(|&it| {
            let biome = stand.city.biome(it);
            biome != Biome::Water && biome != stand.city.biome(cell)
        })?;
        let (x, y) = (cell % self.lay.width, cell / self.lay.width);
        Some(Tile {
            picture: stand.art.pick(Kind::Ground(Biome::Grass), &sprite.key),
            at: self.lay.logical(sprite.at),
            tint: grown(self.tint(near), look::lushness(x, y)),
            is_mirrored: look::of_ground(&sprite.key),
        })
    }

    /// Draws the shores of a water cell and the sides of the map. Returns whether it has shores.
    fn edges(&self, cell: usize, base: &mut Drawing, surface: &mut Drawing) -> bool {
        let is_water = self.is_water[cell];
        let at = Point::new(
            (cell % self.lay.width) as f64,
            (cell / self.lay.width) as f64,
        );
        let middle = self.lay.logical(at);
        let mut has_shore = false;
        for (step, corners) in EDGES {
            let [a, b] = corners.map(|corner| self.lay.logical(at + corner));
            match self.beside(cell, step) {
                Some(beside) if is_water && !self.is_water[beside] => {
                    has_shore = true;
                    // All of it is on the side of the water.
                    let [c, d] = [a, b].map(|it| it * 0.8 + middle * 0.2);
                    surface.polygon(&[a, b, d, c], see_through(0x65_bdad, 0.52));
                    let foam = stroke(see_through(0xdc_f7d7, 0.66), 1.2);
                    surface.trace(Outline::line(c, d), foam);
                }
                None if (a.y + b.y) / 2.0 > middle.y => {
                    let down = |by| move |it: Point| Point::new(it.x, it.y + by);
                    let [c, d] = [a, b].map(down(13.0));
                    let color = match (is_water, a.y < b.y) {
                        (true, _) => 0x17_4255,
                        (false, true) => 0x63_5340,
                        (false, false) => 0x41_3c37,
                    };
                    base.polygon(&[a, b, d, c], solid(color));
                    let color = if is_water { 0x49_9392 } else { 0xab_8b63 };
                    let [c, d] = [a, b].map(down(5.0));
                    base.trace(Outline::line(c, d), stroke(see_through(color, 0.62), 2.0));
                }
                _ => {}
            }
        }
        has_shore
    }
}

/// Two short lines on some water cells.
fn ripple(x: usize, y: usize, at: Point, has_shore: bool, waves: &mut Drawing) {
    if (x * 13 + y * 29) % 11 >= 3 {
        return;
    }
    let length = (4 + (x * 7 + y * 3) % 9) as f64;
    let mut wave = |left: f64, right: f64, down: f64, stroke: Stroke| {
        let y = at.y + down;
        let (from, to) = (Point::new(at.x - left, y), Point::new(at.x + right, y));
        waves.trace(Outline::line(from, to), stroke);
    };
    let opacity = if has_shore { 0.45 } else { 0.23 };
    let light = stroke(see_through(0xc1_f5eb, opacity), 1.0);
    wave(length, length, -1.0, light);
    let dark = stroke(see_through(0xa5_e4df, 0.21), 1.0);
    wave(length / 3.0, length / 2.0, 3.0, dark);
}

fn plain_color(biome: Biome) -> u32 {
    match biome {
        Biome::Water => 0x5f_94bd,
        Biome::Rock => 0xaa_9d78,
        Biome::Forest => 0x68_865f,
        Biome::Grass => 0x8e_a86f,
    }
}

/// Drier or more lush land.
fn grown(tint: u32, lushness: f64) -> u32 {
    let [_, red, green, blue] = tint.to_be_bytes().map(f64::from);
    let dry = 1.0 - lushness;
    rgb(
        red * (0.9 + 0.1 * dry),
        green * (0.97 + 0.03 * lushness),
        blue * (0.88 + 0.12 * lushness),
    )
}

impl Ground {
    /// Without pictures, cells have plain colors.
    pub fn of(stand: Stand, has: impl Fn(Sheet) -> bool) -> Self {
        let lay = stand.lay();
        let land = Land::of(stand.city, lay);
        let mut base = land.base();
        let columns = lay.width.div_ceil(CHUNK);
        let mut chunks = vec![None; columns * lay.height.div_ceil(CHUNK)];
        // In the order in which chunks are first seen.
        let mut order = Vec::new();
        for sprite in stand.ground() {
            let (x, y) = (sprite.at.x as usize, sprite.at.y as usize);
            let cell = y * lay.width + x;
            let position = y / CHUNK * columns + x / CHUNK;
            let (chunk, surface, waves) = chunks[position].get_or_insert_with(|| {
                order.push(position);
                let chunk = Chunk {
                    bounds: Bounds::NONE,
                    tiles: Vec::new(),
                    patches: Vec::new(),
                    surface: Kept::default(),
                    waves: Kept::default(),
                };
                (chunk, Drawing::default(), Drawing::default())
            });
            let at = lay.logical(sprite.at);
            let reach = Point::new(TILE_WIDTH / 2.0 + 2.0, TILE_HEIGHT / 2.0 + 2.0);
            chunk.bounds.include(Bounds {
                from: at - reach,
                to: at + reach,
            });
            // Those pictures have their own shores.
            let is_patch = sprite.picture.sheet == Sheet::Nature && has(Sheet::Nature);
            let mut shores = Drawing::default();
            let has_shore = land.edges(cell, &mut base, &mut shores);
            if !is_patch {
                surface.0.extend(shores.0);
            }
            let is_water = land.is_water[cell];
            let diamond = lay.diamond(sprite.at);
            if has(sprite.picture.sheet) {
                let is_rich = stand.art.is_rich();
                if is_patch && has(Sheet::Ground) {
                    chunk.tiles.extend(land.below(cell, &sprite, stand));
                }
                let tiles = if is_patch {
                    &mut chunk.patches
                } else {
                    &mut chunk.tiles
                };
                tiles.push(Tile {
                    picture: sprite.picture,
                    at,
                    tint: if is_patch && is_water {
                        0xff_ffff
                    } else if is_patch {
                        land.tint(cell)
                    } else if is_rich && !is_water {
                        grown(land.tint(cell), look::lushness(x, y))
                    } else {
                        land.tint(cell)
                    },
                    is_mirrored: if is_rich && !is_patch {
                        look::of_ground(&sprite.key)
                    } else {
                        [false; 2]
                    },
                });
            } else {
                let color = solid(plain_color(stand.city.biome(cell)));
                let edge = stroke(see_through(0x26_3a3c, 0.34), 1.0);
                base.fill_and_trace(Outline::Polygon(diamond.to_vec()), color, edge);
            }
            if stand.art.is_rich() && stand.city.biome(cell) == Biome::Forest {
                let shade = Outline::Haze(at, 30.0, 15.0);
                surface.fill(shade, see_through(0x1d_4a1c, 0.42));
            }
            let is_buildable = stand.city.world.terrain().buildable[cell] != 0;
            if !is_buildable && !is_water && !is_patch {
                surface.polygon(&diamond, see_through(0xe6_d7b1, 0.1));
            }
            if is_water && !is_patch {
                ripple(x, y, at, has_shore, waves);
            }
        }
        let chunks = order.into_iter().filter_map(|it| {
            let (chunk, surface, waves) = chunks[it].take()?;
            Some(Chunk {
                surface: Kept::of(surface),
                waves: Kept::of(waves),
                ..chunk
            })
        });
        Self {
            base: Kept::of(base),
            chunks: chunks.collect(),
        }
    }
}
