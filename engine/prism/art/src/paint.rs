//! Pictures of 8 bits for red, green, blue and alpha, and how sheets are made of them.

use std::fs;
use std::io;
use std::path::Path;

use prism_game::scene::art::{Catalog, Layout, Picture, Sheet, sheet_height};

use crate::ground::{ForestFloor, Grass, Light, Street};
use crate::job::{Layer, Model, Shot, models, shots};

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
    const PARTS: usize = 3;
    let Layout { width, height, .. } = Sheet::Ground.layout();
    let mut image = Image::new(width, height);
    image.each(|x, y, pixel| {
        let (mut sum, mut count) = ([0.0; 3], 0.0);
        for part in 0..PARTS * PARTS {
            let off = |part: usize| (part as f64 + 0.5) / PARTS as f64;
            let x = x as f64 + off(part % PARTS) - width as f64 / 2.0;
            let y = y as f64 + off(part / PARTS) - height as f64 / 2.0;
            if x.abs() / 2.0 + y.abs() <= HALF_HEIGHT {
                let (a, b) = (x / 96.0, y / 48.0);
                let color = paint(f64::midpoint(a, b), (b - a) / 2.0);
                sum = [0, 1, 2].map(|at| sum[at] + color[at].clamp(0.0, 1.0));
                count += 1.0;
            }
        }
        if count > 0.0 {
            let [red, green, blue] = sum.map(|it| byte(it / count));
            let alpha = byte(count / (PARTS * PARTS) as f64);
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
            let street = Street::new(slot / 16 % 2 == 1, slot % 16, slot / 32);
            flat(|x, y| street.at(x, y))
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
        Sheet::Lots | Sheet::Yards => Ok(read(Layer::Flat)?.cut()),
        Sheet::Shadows | Sheet::Shades => Ok(read(Layer::Shadow)?.shadow()),
        Sheet::Cars => Ok(read(Layer::Solid)?.over(&read(Layer::Shadow)?.shadow())),
        _ => read(Layer::Solid),
    }
}

/// Shows models on their lots, to judge them without rendering whole sheets.
pub fn preview(models: &[Model], folder: &Path, file: &Path) -> io::Result<()> {
    const CELL: (usize, usize) = (420, 360);
    const COLUMNS: usize = 5;
    const MIDDLE: (usize, usize) = (130, 296);
    let shown = models
        .iter()
        .flat_map(|it| (0..it.sides).map(move |side| (it, side)));
    let shown: Vec<_> = shown.collect();
    let rows = shown.len().div_ceil(COLUMNS);
    let mut all = Image::from_fn(COLUMNS * CELL.0, rows * CELL.1, |_, _| [0.52, 0.65, 0.36]);
    for (at, (model, side)) in shown.into_iter().enumerate() {
        let picture = Picture {
            slot: model.picture.slot + side,
            ..model.picture
        };
        let shots = shots(model, &Sheet::ALL, true);
        let corner = (at % COLUMNS * CELL.0, at / COLUMNS * CELL.1);
        let layers = [picture.lot(), picture.shadow(), Some(picture)];
        for picture in layers.into_iter().flatten() {
            let layout = picture.sheet.layout();
            let image = returned(&shots, picture, folder)?;
            // Soft shadows have fewer pixels.
            let zoom = (layout.scale * 3.0).round() as usize;
            for y in 0..layout.height * zoom {
                for x in 0..layout.width * zoom {
                    let left = corner.0 + MIDDLE.0 + x;
                    let top = corner.1 + MIDDLE.1 + y;
                    let (Some(x), Some(y)) = (
                        left.checked_sub(layout.anchor.0 * zoom),
                        top.checked_sub(layout.anchor.1 * zoom),
                    ) else {
                        continue;
                    };
                    let place = (y * all.width + x) * 4;
                    let from = (top - corner.1 - MIDDLE.1) / zoom * layout.width;
                    let from = (from + (left - corner.0 - MIDDLE.0) / zoom) * 4;
                    let is_inside = x / CELL.0 == at % COLUMNS && y / CELL.1 == at / COLUMNS;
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
    let is_painted = matches!(sheet, Sheet::Streets | Sheet::Ground);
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
