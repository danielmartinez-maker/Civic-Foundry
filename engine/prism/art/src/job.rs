//! What Blender has to do for each model. It gets shapes, paints and a camera, and returns
//! pictures.

use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use prism_game::scene::art::{Catalog, Layout, Picture, Sheet};
use serde::Serialize;

use crate::cars::on_street;
use crate::color::{Finish, Paint, linear, shade};
use crate::kits::kit;
use crate::paint::Image;
use crate::plants::plant;
use crate::scene::{Part, Scene, Skin, Spot};
use crate::{homes, shops};

/// Pixels of the map without zoom that a cell is wide.
const CELL: f64 = 64.0;
/// How many pixels a lawn is wide, for all of a cell.
const LAWN: usize = 384;

/// Something to model.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    /// Without its style and side.
    pub name: String,
    pub style: usize,
    /// Its picture from the first side.
    pub picture: Picture,
    pub sides: usize,
}

/// Everything in the catalog that is on a sheet of models.
pub fn models(catalog: &Catalog) -> Vec<Model> {
    let modeled = catalog.entries().iter().filter_map(|entry| {
        let sides = match entry.picture.sheet {
            Sheet::Homes | Sheet::Shops | Sheet::Cars => 4,
            Sheet::Flora => 1,
            _ => return None,
        };
        let name = entry.name.strip_suffix("_o0")?;
        // The first style is the one without a number.
        let (name, style) = name.rsplit_once("_v").unwrap_or((name, "01"));
        Some(Model {
            name: name.to_owned(),
            style: style.parse::<usize>().ok()? - 1,
            picture: entry.picture,
            sides,
        })
    });
    modeled.collect()
}

impl Model {
    pub fn build(&self) -> Scene {
        let mut scene = Scene::default();
        let (into, style) = (&mut scene, self.style);
        match self.name.as_str() {
            "res_low_detached_01" => homes::cottage(into, style),
            "res_low_detached_02" => homes::family_house(into, style),
            "res_low_detached_03" => homes::ranch(into, style),
            "com_low_corner_01" => shops::corner_shop(into, style),
            "com_low_strip_01" => shops::strip_mall(into, style),
            "com_low_office_01" => shops::small_office(into, style),
            "vehicle_sedan_01" => on_street(into, false, style),
            "vehicle_suv_01" => on_street(into, true, style),
            name if name.starts_with("street_") || name.starts_with("recreation_") => {
                kit(into, name, style);
            }
            name => plant(into, name, style),
        }
        scene
    }
}

/// What a picture shows of a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layer {
    /// All that stands on the ground.
    Solid,
    /// The garden or yard.
    Flat,
    Shadow,
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub layer: Layer,
    pub picture: Picture,
    /// How many times it was turned clockwise.
    pub side: usize,
}

impl Shot {
    pub fn file(&self, folder: &Path) -> PathBuf {
        let Picture { sheet, slot } = self.picture;
        folder.join(format!("{}-{slot}-{:?}.rgba", sheet.name(), self.layer))
    }
}

/// All pictures of a model that go on one of these sheets.
pub fn shots(model: &Model, sheets: &[Sheet]) -> Vec<Shot> {
    let mut shots = Vec::new();
    for side in 0..model.sides {
        let picture = Picture {
            slot: model.picture.slot + side,
            ..model.picture
        };
        let mut shoot = |layer, picture: Option<Picture>| {
            let wanted = picture.filter(|it| sheets.contains(&it.sheet));
            shots.extend(wanted.map(|picture| Shot {
                layer,
                picture,
                side,
            }));
        };
        shoot(Layer::Solid, Some(picture));
        shoot(Layer::Flat, picture.lot());
        // Cars move, so they carry their shadow with them.
        let is_car = picture.sheet == Sheet::Cars;
        shoot(
            Layer::Shadow,
            if is_car {
                Some(picture)
            } else {
                picture.shadow()
            },
        );
    }
    shots
}

/// The file format that Blender's side reads.
#[derive(Serialize)]
struct Job<'a> {
    paints: Vec<Coat>,
    parts: Vec<Shape>,
    lawns: Vec<PathBuf>,
    shots: Vec<Frame>,
    light: &'a Light,
}

#[derive(Serialize)]
struct Coat {
    finish: Finish,
    color: [f64; 3],
    /// Its darkest and lightest tone, for finishes with a pattern.
    tones: [[f64; 3]; 2],
}

#[derive(Serialize)]
struct Shape {
    corners: Vec<[f64; 3]>,
    faces: Vec<Vec<usize>>,
    paint: Option<usize>,
    lawn: Option<usize>,
    leaves: Option<Vec<[f64; 3]>>,
    flat: bool,
    smooth: bool,
    bevel: f64,
}

#[derive(Serialize)]
struct Frame {
    file: PathBuf,
    layer: Layer,
    size: [usize; 2],
    /// How many cells it is wide.
    width: f64,
    /// Where the camera is.
    from: [f64; 3],
    samples: usize,
    turn: f64,
}

#[derive(Serialize)]
struct Light {
    /// The directions to the right, to the top and toward the camera.
    camera: [[f64; 3]; 3],
    /// Which way it shines.
    sun: [f64; 3],
    sun_color: [f64; 3],
    sun_energy: f64,
    /// With the sun, it is white on level ground, so that this keeps the color it was given
    /// and meets the painted ground without a seam.
    sky: [f64; 3],
}

const RIGHT: Spot = Spot(FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0);
const AWAY: Spot = Spot(-FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0);

/// The camera looks down so that a cell is twice as wide as it is high.
fn camera() -> [Spot; 3] {
    let (down, level) = (0.5, 0.75_f64.sqrt());
    let up = AWAY * down + Spot(0.0, 0.0, level);
    let toward = AWAY * -level + Spot(0.0, 0.0, down);
    [RIGHT, up, toward]
}

fn array(Spot(x, y, z): Spot) -> [f64; 3] {
    [x, y, z]
}

fn light() -> Light {
    // Shadows fall to the right on screen and a little away from the viewer.
    let (high, level) = 50.0_f64.to_radians().sin_cos();
    let way = (RIGHT * 0.93 + AWAY * 0.37).unit() * level;
    Light {
        camera: camera().map(array),
        sun: array(way - Spot(0.0, 0.0, high)),
        sun_color: [1.0, 0.94, 0.83],
        sun_energy: 0.66 * PI / high,
        sky: [0.34, 0.3796, 0.4522],
    }
}

fn frame(shot: &Shot, folder: &Path) -> Frame {
    let Layout {
        width,
        height,
        anchor,
        scale,
        ..
    } = shot.picture.sheet.layout();
    let pixels_per_cell = CELL / scale / SQRT_2;
    let off = |size: usize, anchor: usize| (size as f64 / 2.0 - anchor as f64) / pixels_per_cell;
    let [right, up, toward] = camera();
    let from = toward * 20.0 + right * off(width, anchor.0) - up * off(height, anchor.1);
    Frame {
        file: shot.file(folder),
        layer: shot.layer,
        size: [width, height],
        width: width as f64 / pixels_per_cell,
        from: array(from),
        samples: match shot.layer {
            Layer::Solid => 72,
            Layer::Flat => 32,
            Layer::Shadow => 40,
        },
        turn: -(shot.side as f64) * PI / 2.0,
    }
}

fn coat(paint: Paint) -> Coat {
    let (low, high) = match paint.finish {
        Finish::Siding => (0.84, 1.05),
        Finish::Brick => (0.78, 1.14),
        _ => (1.0, 1.0),
    };
    Coat {
        finish: paint.finish,
        color: linear(paint.color),
        tones: [low, high].map(|by| linear(shade(paint.color, by))),
    }
}

/// Writes all that Blender needs for a model, with the pictures to return to `folder`.
pub fn write(scene: &Scene, shots: &[Shot], folder: &Path, file: &Path) -> io::Result<()> {
    let mut paints: Vec<Paint> = Vec::new();
    let mut lawns = Vec::new();
    let mut parts = Vec::new();
    for part in &scene.parts {
        let mut shape = shape(part);
        match &part.skin {
            Skin::Plain(paint) => {
                let known = paints.iter().position(|it| it == paint);
                shape.paint = Some(known.unwrap_or_else(|| {
                    paints.push(*paint);
                    paints.len() - 1
                }));
            }
            Skin::Leaves(lights) => shape.leaves = Some(lights.clone()),
            Skin::Lawn(grass) => {
                // The first row is in the south.
                let at = |step: usize| (step as f64 + 0.5) / LAWN as f64 - 0.5;
                let image = Image::from_fn(LAWN, LAWN, |x, y| grass.at(at(x), -at(y)));
                let path = file.with_extension(format!("{}.rgba", lawns.len()));
                fs::write(&path, &image.pixels)?;
                shape.lawn = Some(lawns.len());
                lawns.push(path);
            }
        }
        parts.push(shape);
    }
    let job = Job {
        paints: paints.into_iter().map(coat).collect(),
        parts,
        lawns,
        shots: shots.iter().map(|shot| frame(shot, folder)).collect(),
        light: &light(),
    };
    fs::write(file, serde_json::to_string(&job)?)
}

fn shape(part: &Part) -> Shape {
    // A millionth of a cell is enough.
    let round = |it: f64| (it * 1e6).round() / 1e6;
    Shape {
        corners: part
            .corners
            .iter()
            .map(|&it| array(it).map(round))
            .collect(),
        faces: part.faces.clone(),
        paint: None,
        lawn: None,
        leaves: None,
        flat: part.is_flat,
        smooth: part.is_smooth,
        bevel: part.bevel,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_of_a_model_is_taken_once() {
        let catalog = Catalog::new();
        let sheets = [
            Sheet::Homes,
            Sheet::Shops,
            Sheet::Flora,
            Sheet::Cars,
            Sheet::Lots,
            Sheet::Shadows,
        ];
        let mut taken = Vec::new();
        for model in models(&catalog) {
            taken.extend(shots(&model, &sheets).into_iter().map(|it| it.picture));
        }
        for sheet in sheets {
            let count = catalog
                .entries()
                .iter()
                .filter(|it| it.picture.sheet == sheet)
                .count();
            let mut slots: Vec<_> = taken
                .iter()
                .filter(|it| it.sheet == sheet)
                .map(|it| it.slot)
                .collect();
            slots.sort_unstable();
            let each = if sheet == Sheet::Cars { 2 } else { 1 };
            assert_eq!(slots.len(), count * each, "{sheet:?}");
            slots.dedup();
            assert!(slots.into_iter().eq(0..count), "{sheet:?}");
        }
    }

    #[test]
    fn models_are_the_same_each_time_and_stay_near_their_cell() {
        for model in models(&Catalog::new()) {
            let (one, other) = (model.build(), model.build());
            assert!(!one.parts.is_empty(), "{model:?}");
            assert_eq!(one.parts.len(), other.parts.len(), "{model:?}");
            for (part, same) in one.parts.iter().zip(&other.parts) {
                assert_eq!(part.corners, same.corners, "{model:?}");
                for &Spot(x, y, z) in &part.corners {
                    assert!(x.is_finite() && y.is_finite() && z.is_finite(), "{model:?}");
                    assert!(
                        x.abs().max(y.abs()) < 0.75 && z < 1.1,
                        "{model:?} {x} {y} {z}"
                    );
                }
                let corners = part.corners.len();
                assert!(
                    part.faces.iter().flatten().all(|&at| at < corners),
                    "{model:?}"
                );
            }
        }
    }

    #[test]
    fn a_cell_is_twice_as_wide_as_high() {
        let [right, up, _] = camera();
        let dot = |a: Spot, b: Spot| a.0 * b.0 + a.1 * b.1 + a.2 * b.2;
        let across = Spot(1.0, 1.0, 0.0);
        let along = Spot(-1.0, 1.0, 0.0);
        assert!((dot(across, right) - 2.0 * dot(along, up)).abs() < 1e-9);
        assert!(dot(along, right).abs() < 1e-9);
    }
}
