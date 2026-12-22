//! Elevation maps that players import, from `parseTerrainRaster` in
//! `ScenarioWorldDefinition.ts`.

use serde_json::{Map, Value};

use crate::world::types::SurfaceWaterClass;

const MAX_BYTES: usize = 1024 * 1024;
const FORMAT: &str = "civic-foundry-terrain-v1";
/// Also says what size to resample to.
const RESAMPLED_FORMAT: &str = "civic-foundry-terrain-v2";
const FIELDS: [&str; 7] = [
    "format",
    "width",
    "height",
    "metersPerCell",
    "seed",
    "elevationMeters",
    "waterClass",
];
const TARGET_FIELDS: [&str; 2] = ["targetWidth", "targetHeight"];

/// Codes are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum RasterError {
    TooLarge = 1,
    Json = 2,
    NotAnObject = 3,
    Format = 4,
    Size = 5,
    Spacing = 6,
    Seed = 7,
    Elevation = 8,
    Water = 9,
    TargetSize = 10,
    AspectRatio = 11,
    TargetSpacing = 12,
    NoLandAtEdge = 13,
}

/// Row-major cells, already at the size of the map to make.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainRaster {
    pub seed: u32,
    pub width: usize,
    pub height: usize,
    pub meters_per_cell: f64,
    pub elevation: Vec<f64>,
    pub water: Vec<SurfaceWaterClass>,
}

impl TerrainRaster {
    pub fn parse(text: &[u8]) -> Result<Self, RasterError> {
        if text.len() > MAX_BYTES {
            return Err(RasterError::TooLarge);
        }
        let raw: Value = serde_json::from_slice(text).map_err(|_| RasterError::Json)?;
        let fields = raw.as_object().ok_or(RasterError::NotAnObject)?;
        let is_resampled = check_format(fields)?;

        let number = |name: &str| fields.get(name).and_then(Value::as_f64);
        let size = |name: &str| {
            number(name)
                .filter(|size| size.fract() == 0.0 && (8.0..=128.0).contains(size))
                .map(|size| size as usize)
        };
        let is_spacing = |meters: &f64| (5.0..=250.0).contains(meters);
        let (width, height) = size("width").zip(size("height")).ok_or(RasterError::Size)?;
        let meters_per_cell = number("metersPerCell")
            .filter(is_spacing)
            .ok_or(RasterError::Spacing)?;
        let seed = number("seed")
            .filter(|seed| seed.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(seed))
            .ok_or(RasterError::Seed)? as u32;
        let cells = width * height;
        let source = Self {
            seed,
            width,
            height,
            meters_per_cell,
            elevation: read_cells(fields, "elevationMeters", cells, |value| {
                value
                    .as_f64()
                    .filter(|meters| (-500.0..=9000.0).contains(meters))
            })
            .ok_or(RasterError::Elevation)?,
            water: read_cells(fields, "waterClass", cells, read_water).ok_or(RasterError::Water)?,
        };

        let raster = if is_resampled {
            let (width, height) = size("targetWidth")
                .zip(size("targetHeight"))
                .ok_or(RasterError::TargetSize)?;
            if width * source.height != height * source.width {
                return Err(RasterError::AspectRatio);
            }
            let meters_per_cell = meters_per_cell * source.width as f64 / width as f64;
            if !is_spacing(&meters_per_cell) {
                return Err(RasterError::TargetSpacing);
            }
            source.resample(width, height, meters_per_cell)
        } else {
            source
        };
        if raster.has_land_at_edge() {
            Ok(raster)
        } else {
            Err(RasterError::NoLandAtEdge)
        }
    }

    /// Blends heights, and takes water from the nearest cell.
    fn resample(self, width: usize, height: usize, meters_per_cell: f64) -> Self {
        if (width, height) == (self.width, self.height) {
            return Self {
                meters_per_cell,
                ..self
            };
        }
        let blend = |a: f64, b: f64, share: f64| a + (b - a) * share;
        let columns: Vec<_> = (0..width)
            .map(|x| Sample::new(x, self.width, width))
            .collect();
        let cells = width * height;
        let (mut elevation, mut water) = (Vec::with_capacity(cells), Vec::with_capacity(cells));
        for y in 0..height {
            let row = Sample::new(y, self.height, height);
            for column in &columns {
                let along = |y: usize| {
                    blend(
                        self.elevation[y * self.width + column.before],
                        self.elevation[y * self.width + column.after],
                        column.share,
                    )
                };
                elevation.push(blend(along(row.before), along(row.after), row.share));
                water.push(self.water[row.nearest * self.width + column.nearest]);
            }
        }
        Self {
            width,
            height,
            meters_per_cell,
            elevation,
            water,
            ..self
        }
    }

    /// A road into the city needs dry ground at the edge of the map.
    fn has_land_at_edge(&self) -> bool {
        self.water.iter().enumerate().any(|(cell, water)| {
            let (x, y) = (cell % self.width, cell / self.width);
            *water == SurfaceWaterClass::None
                && (x == 0 || x == self.width - 1 || y == 0 || y == self.height - 1)
        })
    }
}

/// Where a new row or column falls between the old ones.
struct Sample {
    before: usize,
    after: usize,
    /// How far it is from `before` to `after`, from 0 to 1.
    share: f64,
    nearest: usize,
}

impl Sample {
    fn new(position: usize, from: usize, to: usize) -> Self {
        // The middle of the new cell, in old cells.
        let middle = ((2 * position + 1) * from) as f64 / (2 * to) as f64;
        let last = (from - 1) as f64;
        let place = (middle - 0.5).clamp(0.0, last);
        let before = place.floor() as usize;
        Self {
            before,
            after: (before + 1).min(from - 1),
            share: place - before as f64,
            nearest: middle.floor() as usize,
        }
    }
}

/// Whether it asks for resampling.
fn check_format(fields: &Map<String, Value>) -> Result<bool, RasterError> {
    let is_resampled = match fields.get("format").and_then(Value::as_str) {
        Some(FORMAT) => false,
        Some(RESAMPLED_FORMAT) => true,
        _ => return Err(RasterError::Format),
    };
    let is_known = |name: &String| {
        FIELDS.contains(&name.as_str()) || (is_resampled && TARGET_FIELDS.contains(&name.as_str()))
    };
    if fields.keys().all(is_known) {
        Ok(is_resampled)
    } else {
        Err(RasterError::Format)
    }
}

/// `None` unless there is one valid value per cell.
fn read_cells<T>(
    fields: &Map<String, Value>,
    name: &str,
    cells: usize,
    read: impl Fn(&Value) -> Option<T>,
) -> Option<Vec<T>> {
    let values = fields.get(name)?.as_array()?;
    (values.len() == cells)
        .then(|| values.iter().map(read).collect())
        .flatten()
}

fn read_water(value: &Value) -> Option<SurfaceWaterClass> {
    Some(match value.as_str()? {
        "none" => SurfaceWaterClass::None,
        "lake" => SurfaceWaterClass::Lake,
        "river" => SurfaceWaterClass::River,
        "coast" => SurfaceWaterClass::Coast,
        _ => return None,
    })
}
