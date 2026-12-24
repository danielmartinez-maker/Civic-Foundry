//! Pictures of 8 bits for red, green, blue and alpha, and how sheets are made of them.

use std::fs;
use std::io;
use std::path::Path;

use prism_game::scene::art::{Catalog, Layout, Picture, Sheet, sheet_height};
use prism_game::scene::extras::{Patch, Paving, RoadKind};
use prism_game::scene::look;

use crate::ground::{ForestFloor, Grass, Light, Street};
use crate::job::{Layer, Model, Shot, models, shots};
use crate::nature::Wild;

const SHADOW: [u8; 3] = [18, 32, 52];
/// Pixels of a cell that is painted flat. It is a little larger than its place, so that no
/// gaps show between cells.
const HALF_HEIGHT: f64 = 48.0 + 1.5;

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    /// Row after row.
    pub pixels: Vec<u8>,
}

fn byte(light: f64) -> u8 {
    (light.clamp(0.0, 1.0) * 255.0).round() as u8
}

impl Image {
    pub fn new(width: usize, height: usize) -> Self {
        let pixels = vec![0; width * height * 4];
        Self {
            width,
            height,
            pixels,
        }
    }

    pub fn from_fn(width: usize, height: usize, at: impl Fn(usize, usize) -> Light) -> Self {
        let mut image = Self::new(width, height);
        for (place, pixel) in image.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let [red, green, blue] = at(place % width, place / width).map(byte);
            pixel.copy_from_slice(&[red, green, blue, 255]);
        }
        image
    }

    /// One that Blender returned.
    fn read(path: &Path, sheet: Sheet) -> io::Result<Self> {
        let Layout { width, height, .. } = sheet.layout();
        let pixels = fs::read(path)?;
        if pixels.len() == width * height * 4 {
            Ok(Self {
                width,
                height,
                pixels,
            })
        } else {
            Err(io::Error::other(format!(
                "{} has the wrong size",
                path.display()
            )))
        }
    }

    fn each(&mut self, mut change: impl FnMut(usize, usize, &mut [u8; 4])) {
        for (place, pixel) in self.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            change(place % self.width, place / self.width, pixel);
        }
    }

    fn put(&mut self, other: &Self, (left, top): (usize, usize)) {
        for (row, line) in other.pixels.chunks_exact(other.width * 4).enumerate() {
            let start = ((top + row) * self.width + left) * 4;
            self.pixels[start..start + line.len()].copy_from_slice(line);
        }
    }

    /// Cuts a garden to its cell.
    fn cut(mut self) -> Self {
        let (width, height) = (self.width as f64, self.height as f64);
        self.each(|x, y, pixel| {
            let (x, y) = (x as f64 + 0.5 - width / 2.0, y as f64 + 0.5 - height / 2.0);
            pixel[3] = byte(HALF_HEIGHT - x.abs() / 2.0 - y.abs() + 0.5);
        });
        self
    }

    /// All shadows have the same color, and faint ones are left out.
    fn shadow(mut self) -> Self {
        self.each(|_, _, pixel| {
            pixel[..3].copy_from_slice(&SHADOW);
            let alpha = (f64::from(pixel[3]) * 0.86) as u8;
            pixel[3] = if alpha < 5 { 0 } else { alpha };
        });
        self
    }

    fn over(mut self, below: &Self) -> Self {
        for (pixel, below) in self
            .pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(below.pixels.as_chunks::<4>().0)
        {
            let (above, under) = (f64::from(pixel[3]) / 255.0, f64::from(below[3]) / 255.0);
            let alpha = above + under * (1.0 - above);
            for channel in 0..3 {
                let (one, other) = (f64::from(pixel[channel]), f64::from(below[channel]));
                let color = (one * above + other * under * (1.0 - above)) / alpha.max(1e-6);
                pixel[channel] = color.round() as u8;
            }
            pixel[3] = byte(alpha);
        }
        self
    }

    /// The same as the graphics card does on the map.
    fn dye(&mut self, marks: &Self, factors: [[f32; 3]; 3]) {
        let pixels = self.pixels.as_chunks_mut::<4>().0;
        for (pixel, mark) in pixels.iter_mut().zip(marks.pixels.as_chunks::<4>().0) {
            let [red, green, blue, _] = pixel.map(|it| f32::from(it) / 255.0);
            let light = red * 0.3 + green * 0.59 + blue * 0.11;
            for (factor, &share) in factors.iter().zip(mark) {
                if *factor == [0.0; 3] {
                    continue;
                }
                let share = f32::from(share) / 255.0;
                for channel in 0..3 {
                    let own = f32::from(pixel[channel]) * (1.0 - share);
                    let dyed = (factor[channel] * light).min(1.0) * 255.0 * share;
                    pixel[channel] = (own + dyed).round() as u8;
                }
            }
        }
    }

    /// Joins squares of pixels, by how much of them is there. Edges keep the colors inside, so
    /// that nothing shines through there.
    fn smaller(&self, step: usize) -> Self {
        let (width, height) = (self.width / step, self.height / step);
        Self::from_fn(width, height, |x, y| {
            let (mut sum, mut whole) = ([0.0; 3], 0.0);
            // Beyond the edge, the nearest pixels count a little.
            for (reach, weight) in [(0, 1.0), (step, 0.01)] {
                let near = |at: usize, most: usize| {
                    let from = (at * step).saturating_sub(reach);
                    from..((at + 1) * step + reach).min(most)
                };
                for row in near(y, self.height) {
                    for column in near(x, self.width) {
                        let at = (row * self.width + column) * 4;
                        let pixel = &self.pixels[at..at + 4];
                        let share = f64::from(pixel[3]) / 255.0 * weight;
                        whole += share;
                        for channel in 0..3 {
                            sum[channel] += f64::from(pixel[channel]) / 255.0 * share;
                        }
                    }
                }
            }
            // Fewer levels make smaller files.
            sum.map(|it| (it / whole.max(1e-9) * 15.0).round() / 15.0)
        })
    }

    /// Steps of four levels are invisible here and make files half as large.
    fn simplify(&mut self) {
        self.each(|_, _, pixel| {
            if pixel[3] == 0 {
                pixel.fill(0);
            }
            for channel in &mut pixel[..3] {
                *channel = channel.saturating_add(2) / 4 * 4;
            }
        });
    }

    /// For the last step, which is in Python as nothing here compresses.
    fn write(&self, file: &Path) -> io::Result<()> {
        let mut data = Vec::new();
        data.extend((self.width as u32).to_be_bytes());
        data.extend((self.height as u32).to_be_bytes());
        data.extend(self.filtered());
        fs::write(file, data)
    }

    /// The rows of a PNG file before their compression. Each says how it was predicted from
    /// what is before it.
    fn filtered(&self) -> Vec<u8> {
        let stride = self.width * 4;
        let mut result = Vec::with_capacity((stride + 1) * self.height);
        let mut above = vec![0; stride];
        for line in self.pixels.chunks_exact(stride) {
            let filtered = |kind: u8| -> Vec<u8> {
                let bytes = (0..stride).map(|at| {
                    let left = if at < 4 { 0 } else { line[at - 4] };
                    let corner = if at < 4 { 0 } else { above[at - 4] };
                    let guess = match kind {
                        0 => 0,
                        1 => left,
                        2 => above[at],
                        3 => u8::midpoint(left, above[at]),
                        _ => paeth(left, above[at], corner),
                    };
                    line[at].wrapping_sub(guess)
                });
                bytes.collect()
            };
            let effort = |line: &Vec<u8>| -> u32 {
                line.iter()
                    .map(|&it| u32::from(it.cast_signed().unsigned_abs()))
                    .sum()
            };
            let all = (0..5).map(|kind| (kind, filtered(kind)));
            let best = all.min_by_key(|(_, line)| effort(line));
            let (kind, best) = best.expect("there are five");
            result.push(kind);
            result.extend(best);
            above.copy_from_slice(line);
        }
        result
    }
}

fn paeth(left: u8, above: u8, corner: u8) -> u8 {
    let guess = i32::from(left) + i32::from(above) - i32::from(corner);
    let [a, b, c] = [left, above, corner].map(|it| (guess - i32::from(it)).abs());
    if a <= b && a <= c {
        left
    } else if b <= c {
        above
    } else {
        corner
    }
}

/// Projects a painted cell into its diamond.
fn flat(paint: impl Fn(f64, f64) -> Light) -> Image {
    flat_with_gaps(|x, y| (paint(x, y), 1.0))
}

/// The same for paint that covers only a share of what is below.
fn flat_with_gaps(paint: impl Fn(f64, f64) -> (Light, f64)) -> Image {
    const PARTS: usize = 3;
    let Layout { width, height, .. } = Sheet::Ground.layout();
    let mut image = Image::new(width, height);
    image.each(|x, y, pixel| {
        let (mut sum, mut cover) = ([0.0; 3], 0.0);
        for part in 0..PARTS * PARTS {
            let off = |part: usize| (part as f64 + 0.5) / PARTS as f64;
            let x = x as f64 + off(part % PARTS) - width as f64 / 2.0;
            let y = y as f64 + off(part / PARTS) - height as f64 / 2.0;
            if x.abs() / 2.0 + y.abs() <= HALF_HEIGHT {
                let (a, b) = (x / 96.0, y / 48.0);
                let (color, share) = paint(f64::midpoint(a, b), (b - a) / 2.0);
                sum = [0, 1, 2].map(|at| sum[at] + color[at].clamp(0.0, 1.0) * share);
                cover += share;
            }
        }
        if cover > 0.0 {
            let [red, green, blue] = sum.map(|it| byte(it / cover));
            let alpha = byte(cover / (PARTS * PARTS) as f64);
            pixel.copy_from_slice(&[red, green, blue, alpha]);
        }
    });
    image
}

/// Paints one of the pictures that need no Blender.
fn painted(picture: Picture) -> Image {
    let slot = picture.slot;
    let tile = |first: usize| ((slot - first) * 7) as i64;
    match picture.sheet {
        Sheet::Streets => {
            let kind = [RoadKind::Local, RoadKind::Collector][slot / 16 % 2];
            let arm = |side: usize| (slot & 1 << side != 0).then_some(kind);
            let arms = [0, 1, 2, 3].map(arm);
            let street = Street::new(Paving { kind, arms }, slot / 32);
            flat(|x, y| street.at(x, y))
        }
        Sheet::Avenues => {
            let street = Street::new(Paving::shown(slot), slot);
            flat(|x, y| street.at(x, y))
        }
        Sheet::Nature => {
            let (patch, style) = Patch::shown(slot);
            let wild = Wild::new(patch, style);
            flat_with_gaps(|x, y| wild.at(x, y))
        }
        _ if slot < 20 => {
            let grass = Grass::new(900 + tile(0), 0.35 + 0.1 * (slot % 4) as f64);
            flat(|x, y| grass.at(x, y))
        }
        _ => {
            let floor = ForestFloor::new(1300 + tile(20));
            flat(|x, y| floor.at(x, y))
        }
    }
}

fn returned(shots: &[Shot], picture: Picture, folder: &Path) -> io::Result<Image> {
    let read = |layer: Layer| {
        let shot = shots
            .iter()
            .find(|it| it.picture == picture && it.layer == layer);
        let shot = shot.expect("each picture was taken");
        Image::read(&shot.file(folder), picture.sheet)
    };
    match picture.sheet {
        Sheet::Lots | Sheet::Yards | Sheet::MoreLots => Ok(read(Layer::Flat)?.cut()),
        Sheet::Shadows | Sheet::Shades | Sheet::MoreShades => Ok(read(Layer::Shadow)?.shadow()),
        sheet if sheet.moves() => Ok(read(Layer::Solid)?.over(&read(Layer::Shadow)?.shadow())),
        _ => read(Layer::Solid),
    }
}

/// Some that a model could have on the map.
fn dyes_of(model: &Model) -> [[f32; 3]; 3] {
    let name = format!("{}{}", model.name, model.style);
    let dyes = match model.picture.sheet {
        Sheet::Traffic => look::of_car(&name),
        Sheet::Fleet => look::of_fleet(look::vehicle_of(model.picture), &name),
        Sheet::People => look::of_person(&name),
        _ => look::of_building(model.picture, &name),
    };
    let palette = look::palette();
    dyes.map(|it| palette[usize::from(it)].factor())
}

/// The two sides of a model that a preview shows.
fn previewed(model: &Model) -> Vec<usize> {
    let sides = [0, 1 + model.sides / 8 * 2];
    sides[..model.sides.min(2)].to_vec()
}

pub fn is_previewed(model: &Model, shot: &Shot) -> bool {
    let sides = previewed(model).into_iter();
    let turns = sides.map(|it| it as f64 / model.sides as f64);
    turns.into_iter().any(|it| it == shot.turn)
}

/// Shows models on their lots, to judge them without rendering whole sheets.
pub fn preview(models: &[Model], folder: &Path, file: &Path) -> io::Result<()> {
    let is_small = models.iter().all(|it| it.picture.sheet.moves());
    let (cell, columns, center) = if is_small {
        ((180, 130), 10, (90, 85))
    } else {
        ((420, 360), 5, (130, 296))
    };
    let shown = models
        .iter()
        .flat_map(|it| previewed(it).into_iter().map(move |side| (it, side)));
    let shown: Vec<_> = shown.collect();
    let rows = shown.len().div_ceil(columns);
    let mut all = Image::from_fn(columns * cell.0, rows * cell.1, |_, _| [0.52, 0.65, 0.36]);
    for (at, (model, side)) in shown.into_iter().enumerate() {
        let picture = Picture {
            slot: model.picture.slot + side,
            ..model.picture
        };
        let shots = shots(model, &Sheet::ALL, true);
        let corner = (at % columns * cell.0, at / columns * cell.1);
        let layers = [picture.lot(), picture.shadow(), Some(picture)];
        for picture in layers.into_iter().flatten() {
            let layout = picture.sheet.layout();
            let mut image = returned(&shots, picture, folder)?;
            let mark = shots.iter().find(|it| it.layer == Layer::Dyes);
            if let Some(mark) = mark.filter(|_| picture.sheet.dyes().is_some()) {
                let mark = Shot {
                    picture,
                    ..mark.clone()
                };
                let marks = Image::read(&mark.file(folder), picture.sheet)?;
                image.dye(&marks, dyes_of(model));
            }
            // Soft shadows have fewer pixels.
            let zoom = (layout.scale * 3.0).round() as usize;
            for y in 0..layout.height * zoom {
                for x in 0..layout.width * zoom {
                    let left = corner.0 + center.0 + x;
                    let top = corner.1 + center.1 + y;
                    let (Some(x), Some(y)) = (
                        left.checked_sub(layout.anchor.0 * zoom),
                        top.checked_sub(layout.anchor.1 * zoom),
                    ) else {
                        continue;
                    };
                    let place = (y * all.width + x) * 4;
                    let from = (top - corner.1 - center.1) / zoom * layout.width;
                    let from = (from + (left - corner.0 - center.0) / zoom) * 4;
                    let is_inside = x / cell.0 == at % columns && y / cell.1 == at / columns;
                    if !is_inside {
                        continue;
                    }
                    let alpha = f64::from(image.pixels[from + 3]) / 255.0;
                    for channel in 0..3 {
                        let below = f64::from(all.pixels[place + channel]);
                        let above = f64::from(image.pixels[from + channel]);
                        let light = above * alpha + below * (1.0 - alpha);
                        all.pixels[place + channel] = light.round() as u8;
                    }
                }
            }
        }
    }
    all.write(file)
}

/// Puts all pictures of a sheet together and writes it.
pub fn pack(catalog: &Catalog, sheet: Sheet, folder: &Path, file: &Path) -> io::Result<()> {
    let layout = sheet.layout();
    let mut all = Image::new(layout.columns * layout.width, sheet_height(catalog, sheet));
    let is_painted = matches!(
        sheet,
        Sheet::Streets | Sheet::Ground | Sheet::Avenues | Sheet::Nature
    );
    let shots: Vec<_> = if is_painted {
        Vec::new()
    } else {
        let models = models(catalog);
        models
            .iter()
            .flat_map(|it| shots(it, &[sheet], false))
            .collect()
    };
    let pictures = catalog.entries().iter().map(|it| it.picture);
    for picture in pictures.filter(|it| it.sheet == sheet) {
        let image = if is_painted {
            painted(picture)
        } else {
            returned(&shots, picture, folder)?
        };
        all.put(&image, picture.corner());
    }
    all.simplify();
    all.write(file)
}

/// Puts together what says how the pictures of a sheet can be dyed.
pub fn pack_dyes(catalog: &Catalog, sheet: Sheet, folder: &Path, file: &Path) -> io::Result<()> {
    // Large pictures do not need all of their pixels for that.
    let step = if sheet.moves() { 1 } else { 2 };
    let layout = sheet.layout();
    let size = (layout.width / step, layout.height / step);
    let height = sheet_height(catalog, sheet) / layout.height * size.1;
    let mut all = Image::from_fn(layout.columns * size.0, height, |_, _| [0.0; 3]);
    let models = models(catalog);
    for model in models.iter().filter(|it| it.picture.sheet == sheet) {
        for shot in shots(model, &[sheet], false) {
            if shot.layer != Layer::Dyes {
                continue;
            }
            let image = Image::read(&shot.file(folder), sheet)?;
            let slot = shot.picture.slot;
            let corner = (
                slot % layout.columns * size.0,
                slot / layout.columns * size.1,
            );
            all.put(&image.smaller(step), corner);
        }
    }
    all.write(file)
}

/// How many pixels each building on a sheet is high at its walls.
pub fn heights(catalog: &Catalog, sheet: Sheet, file: &Path) -> io::Result<Vec<usize>> {
    let Layout {
        columns,
        width,
        height,
        anchor,
        ..
    } = sheet.layout();
    let pixels = fs::read(file)?;
    let count = sheet_height(catalog, sheet) / height * columns;
    let of_slot = |slot: usize| {
        let (left, top) = (slot % columns * width, slot / columns * height);
        let mut highest = 0;
        for y in 0..height {
            for x in 0..width {
                let at = (top + y) * columns * width + left + x;
                if pixels[at * 4 + 3] > 127 {
                    // The ground of a cell is 96 pixels wide on each side, and half as deep.
                    let line = anchor.1 + 48 - x.abs_diff(anchor.0).min(96) / 2;
                    highest = highest.max(line.saturating_sub(y));
                }
            }
        }
        highest
    };
    Ok((0..count).map(of_slot).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_of_a_file_can_be_restored() {
        let image = Image::from_fn(9, 5, |x, y| {
            [x as f64 / 9.0, y as f64 / 5.0, (x * y % 3) as f64 / 3.0]
        });
        let filtered = image.filtered();
        let mut above = vec![0; 36];
        for (row, line) in filtered.as_chunks::<37>().0.iter().enumerate() {
            let mut restored: Vec<u8> = Vec::new();
            for at in 0..36 {
                let left = if at < 4 { 0 } else { restored[at - 4] };
                let corner = if at < 4 { 0 } else { above[at - 4] };
                let guess = match line[0] {
                    0 => 0,
                    1 => left,
                    2 => above[at],
                    3 => u8::midpoint(left, above[at]),
                    _ => paeth(left, above[at], corner),
                };
                restored.push(line[at + 1].wrapping_add(guess));
            }
            assert_eq!(restored, image.pixels[row * 36..(row + 1) * 36]);
            above = restored;
        }
    }

    #[test]
    fn painted_cells_cover_their_place() {
        let image = flat(|_, _| [1.0, 0.5, 0.0]);
        let alpha = |x: usize, y: usize| image.pixels[(y * image.width + x) * 4 + 3];
        for (x, y) in [(99, 51), (4, 51), (194, 51), (99, 4), (99, 97)] {
            assert_eq!(alpha(x, y), 255, "{x} {y}");
        }
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(
            &image.pixels[(51 * image.width + 99) * 4..][..3],
            &[255, 128, 0]
        );
    }
}
