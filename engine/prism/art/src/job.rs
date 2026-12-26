//! What Blender has to do for each model. It gets shapes, paints and a camera, and returns
//! pictures.

use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use prism_game::scene::art::{Catalog, Layout, Model as Kind, Picture, Sheet, visual_hash};
use prism_game::scene::extras::{
    CYCLISTS, FLEET, PEOPLE_ANGLES, VEHICLE_ANGLES, WALKERS, first_lot,
};
use serde::Serialize;

use crate::cars::on_street;
use crate::color::{Finish, Paint, Rgb, linear, shade};
use crate::kits::kit;
use crate::paint::Image;
use crate::people::{Work, cyclist, walker, worker};
use crate::plants::plant;
use crate::scene::{Dye, Part, Scene, Skin, Spot};
use crate::{
    designs, flats, homes, industry, landmarks, offices, power_parks, public, shops, sites, traffic,
};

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
            Sheet::Midrise | Sheet::Workshops | Sheet::Factories => 4,
            Sheet::Towers | Sheet::Offices | Sheet::Public => 4,
            Sheet::Flora | Sheet::Sites => 1,
            Sheet::Traffic | Sheet::Fleet => VEHICLE_ANGLES,
            Sheet::People => PEOPLE_ANGLES,
            sheet if first_lot(sheet).is_some() => 4,
            _ => return None,
        };
        let name = entry.name.strip_suffix("_o0")?;
        // The first style is the one without a number.
        let numbered = name.rsplit_once("_v").and_then(|(name, style)| {
            let style: usize = style.parse().ok()?;
            Some((name, style))
        });
        let (name, style) = numbered.unwrap_or((name, 1));
        Some(Model {
            name: name.to_owned(),
            style: style - 1,
            picture: entry.picture,
            sides,
        })
    });
    modeled.collect()
}

/// How much higher floors and doors are than they are modeled, so that they are as high as
/// those of houses, which the scale of the map follows: a cell is 16 meters wide.
fn raised(name: &str) -> f64 {
    match name.strip_prefix("more_").unwrap_or(name) {
        "res_high_slab_01" | "res_high_podium_01" | "res_high_tower_01" => 1.4,
        "com_high_hotel_01" => 1.35,
        "com_high_office_01" | "com_high_corporate_01" | "com_mid_hotel_01" => 1.3,
        "com_mid_block_01" => 1.15,
        "tower" | "office" => 1.3,
        "shop" => 1.1,
        "com_low_strip_01" | "com_low_office_01" | "factory" => 1.2,
        "flats" | "store" | "workshop" | "depot" => 1.25,
        name if name.starts_with("res_mid") || name.starts_with("com_mid") => 1.25,
        name if name.starts_with("ind_low") || name.starts_with("ind_mid") => 1.25,
        name if name.starts_with("ind_high") => 1.2,
        name if name.starts_with("civic") || name.starts_with("utility") => 1.2,
        _ => 1.0,
    }
}

impl Model {
    pub fn build(&self) -> Scene {
        let mut scene = if self.picture.sheet.is_extra() {
            self.build_extra()
        } else {
            self.build_shared()
        };
        scene.raise(raised(&self.name));
        scene
    }

    /// One of those that the reference shows too.
    fn build_shared(&self) -> Scene {
        let mut scene = Scene::default();
        let (into, style) = (&mut scene, self.style);
        match self.name.as_str() {
            "res_low_detached_01" => homes::cottage(into, style),
            "res_low_detached_02" => homes::family_house(into, style),
            "res_low_detached_03" => homes::ranch(into, style),
            "com_low_corner_01" => shops::corner_shop(into, style),
            "com_low_strip_01" => shops::strip_mall(into, style),
            "com_low_office_01" => shops::small_office(into, style),
            "res_mid_rowhouse_01" => flats::rowhouses(into, style),
            "res_mid_walkup_01" => flats::walkup(into, style),
            "res_mid_courtyard_01" => flats::courtyard(into, style),
            "res_high_slab_01" => flats::slab(into, style),
            "res_high_podium_01" => flats::podium(into, style),
            "res_high_tower_01" => flats::tower(into, style),
            "com_mid_block_01" => offices::block(into, style),
            "com_mid_office_01" => offices::midrise_office(into, style),
            "com_mid_hotel_01" => offices::midrise_hotel(into, style),
            "com_high_office_01" => offices::glass_tower(into, style),
            "com_high_hotel_01" => offices::grand_hotel(into, style),
            "com_high_corporate_01" => offices::headquarters(into, style),
            "ind_low_workshop_01" => industry::workshop(into, style),
            "ind_low_repair_01" => industry::repair(into, style),
            "ind_low_warehouse_01" => industry::warehouse(into, style),
            "ind_mid_distribution_01" => industry::distribution(into, style),
            "ind_mid_logistics_01" => industry::logistics(into, style),
            "ind_mid_factory_01" => industry::factory(into, style),
            "ind_high_plant_01" => industry::plant(into, style),
            "ind_high_processing_01" => industry::processing(into, style),
            "ind_high_manufacturing_01" => industry::manufacturing(into, style),
            "civic_fire_station_01" => public::fire_station(into, style),
            "civic_police_station_01" => public::police_station(into, style),
            "civic_clinic_01" => public::clinic(into, style),
            "civic_elementary_school_01" => public::school(into, style),
            "civic_landfill_01" => public::landfill(into, style, false),
            "civic_recycling_center_01" => public::recycling_center(into, style),
            "civic_hospital_01" => public::hospital(into, style),
            "civic_bus_depot_01" => public::bus_depot(into, style),
            "civic_rail_yard_01" => public::rail_yard(into, style),
            "utility_power_01" => public::power(into, style),
            "utility_water_01" => public::water(into, style),
            "utility_landfill_01" => public::landfill(into, style, true),
            "vehicle_sedan_01" => on_street(into, false, style),
            "vehicle_suv_01" => on_street(into, true, style),
            name if name.starts_with("street_") || name.starts_with("recreation_") => {
                kit(into, name, style);
            }
            name => match name.strip_prefix("construction_") {
                Some(name) => {
                    let (density, stage) = name.split_once('_').expect("it names both");
                    sites::site(into, density, stage, style);
                }
                None => plant(into, name, style),
            },
        }
        scene
    }
}

impl Model {
    /// One of those that only this game has.
    fn build_extra(&self) -> Scene {
        let mut scene = Scene::neutral();
        let (into, design) = (&mut scene, self.style);
        let words: Vec<_> = self.name.splitn(2, '_').collect();
        let number = |at: usize| -> usize {
            let numbers = self.name.split('_').skip(1).map(|it| it.parse().ok());
            numbers
                .collect::<Option<Vec<_>>>()
                .expect("both are numbers")[at]
        };
        match (words[0], words[1]) {
            ("car", name) => traffic::car(into, name),
            ("fleet", name) => traffic::of_fleet(into, name),
            ("person", _) => {
                let (person, pose) = (number(0), number(1));
                match person.checked_sub(WALKERS) {
                    None => walker(into, person, pose),
                    Some(kind) if kind < CYCLISTS => cyclist(into, kind, pose),
                    Some(kind) => {
                        let work = [Work::Carrying, Work::Hammering, Work::Drilling];
                        worker(into, work[kind - CYCLISTS], pose);
                    }
                }
            }
            (_, "house") => designs::house(into, design),
            (_, "shop") => designs::shop(into, design),
            (_, "flats") => designs::flats(into, design),
            (_, "store") => designs::store(into, design),
            (_, "workshop") => designs::workshop(into, design, false),
            (_, "depot") => designs::workshop(into, design, true),
            (_, "factory") => designs::factory(into, design),
            (_, "tower") => designs::tower(into, design),
            (_, "office") => designs::office(into, design),
            (_, "stadium") => landmarks::stadium(into),
            (_, "college") => landmarks::college(into),
            (_, "library") => landmarks::library(into, design),
            (_, "wind_park") => power_parks::wind(into, design),
            (_, "solar_park") => power_parks::sun(into, design),
            (_, name) => unreachable!("there is no design {name}"),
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
    /// Which parts can be dyed.
    Dyes,
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub layer: Layer,
    pub picture: Picture,
    /// How much of a whole turn clockwise it was turned.
    pub turn: f64,
}

impl Shot {
    pub fn file(&self, folder: &Path) -> PathBuf {
        let Picture { sheet, slot } = self.picture;
        folder.join(format!("{}-{slot}-{:?}.rgba", sheet.name(), self.layer))
    }
}

/// All pictures of a model that go on one of these sheets. What styles share is only taken
/// once, except for a model `alone`.
pub fn shots(model: &Model, sheets: &[Sheet], alone: bool) -> Vec<Shot> {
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
                turn: side as f64 / model.sides as f64,
            }));
        };
        shoot(Layer::Solid, Some(picture));
        let below = |it: Option<Picture>| it.filter(|_| alone || picture.is_first_of_form());
        shoot(Layer::Flat, below(picture.lot()));
        // Cars move, so they carry their shadow with them.
        shoot(
            Layer::Shadow,
            if picture.sheet.moves() {
                Some(picture)
            } else {
                below(picture.shadow())
            },
        );
        shoot(
            Layer::Dyes,
            Some(picture).filter(|it| it.sheet.dyes().is_some()),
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
    /// What says how it can be dyed. Lighter white for what shines longer at night.
    dye: [f64; 3],
    panes: Option<Panes>,
}

/// Windows in a wall of glass, some of which are lit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Panes {
    from: [f64; 3],
    size: [f64; 3],
    seed: f64,
    levels: [f64; 5],
}

/// What a paint does at night.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shine {
    None,
    Window(f64),
    Panes(Panes),
    Lamp,
}

/// How light windows are marked. The map turns off darker ones earlier. None is very light, as
/// that would hide how dyed what is right beside it is.
const WINDOWS: [f64; 5] = [0.0, 0.0, 0.2, 0.3, 0.4];

/// Glass that has no room behind it: solar panels, railings and the windows of machines.
const UNLIT: [Rgb; 5] = [0x27_4a78, 0x24_477a, 0x9f_c6cf, 0x2f_4452, 0xa9_ccd3];

fn shine(part: &Part, paint: Paint, sheet: Sheet, slot: usize) -> Shine {
    match paint.finish {
        Finish::Glow => return Shine::Lamp,
        Finish::Glass => {}
        _ => return Shine::None,
    }
    if sheet.moves() {
        // Passengers have light, but drivers do not.
        let has_passengers = sheet == Sheet::Fleet
            && matches!(
                FLEET[slot / VEHICLE_ANGLES].1,
                Kind::Bus | Kind::Brt | Kind::Tram
            );
        return if has_passengers {
            Shine::Window(0.4)
        } else {
            Shine::None
        };
    }
    if part.is_flat || UNLIT.contains(&paint.color) {
        return Shine::None;
    }
    let ends = |axis: usize| {
        let all = part.corners.iter().map(|&it| array(it)[axis]);
        all.fold((f64::MAX, f64::MIN), |it, at| (it.0.min(at), it.1.max(at)))
    };
    let ends = [0, 1, 2].map(ends);
    let lengths = ends.map(|(from, to)| (to - from).max(1e-6));
    let counts = part.panes.unwrap_or_else(|| {
        // Nothing says where its windows are, so they are about as large as elsewhere.
        [(0, 0.12), (1, 0.12), (2, 0.14)]
            .map(|(axis, size)| (lengths[axis] / size).round().max(1.0) as usize)
    });
    let place = ends.map(|(from, to)| ((from + to) * 5e3).round());
    let number = visual_hash(&format!("window|{place:?}")) as usize;
    if counts == [1; 3] {
        return match WINDOWS[number / 8 % WINDOWS.len()] {
            0.0 => Shine::None,
            level => Shine::Window(level),
        };
    }
    let size = [0, 1, 2].map(|axis| lengths[axis] / counts[axis] as f64);
    // A little beside the walls, so that each of them is within one row of rooms.
    let from = [0, 1, 2].map(|axis| ends[axis].0 - size[axis] * 0.02);
    Shine::Panes(Panes {
        from,
        size,
        seed: (number % 1000) as f64,
        levels: WINDOWS,
    })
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

impl Shape {
    /// Whether both can be one part.
    fn is_like(&self, other: &Self) -> bool {
        self.paint.is_some()
            && self.paint == other.paint
            && (self.flat, self.smooth) == (other.flat, other.smooth)
            && self.bevel.total_cmp(&other.bevel).is_eq()
    }

    /// Moves all corners away from the middle by this much.
    fn grow(&mut self, by: f64) {
        for axis in 0..3 {
            let all = self.corners.iter().map(|it| it[axis]);
            let low = all.clone().fold(f64::INFINITY, f64::min);
            let high = all.fold(f64::NEG_INFINITY, f64::max);
            let middle = f64::midpoint(low, high);
            for corner in &mut self.corners {
                corner[axis] += by * (corner[axis] - middle) / (high - middle).max(1e-3);
            }
        }
    }

    /// Lifts its foot out of the ground, which the camera ignores although it is dark in there.
    fn stand(&mut self) {
        const GROUND: f64 = 0.007;
        if self.corners.iter().any(|it| it[2] > 2.0 * GROUND) {
            for corner in &mut self.corners {
                corner[2] = corner[2].max(GROUND);
            }
        }
    }

    fn take_in(&mut self, other: Self) {
        let first = self.corners.len();
        self.corners.extend(other.corners);
        let faces = other.faces.into_iter();
        self.faces
            .extend(faces.map(|face| face.into_iter().map(|at| first + at).collect()));
    }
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
            Layer::Dyes => 12,
        },
        turn: -shot.turn * 2.0 * PI,
    }
}

fn coat(scene: &Scene, (paint, shine): (Paint, Shine)) -> Coat {
    let (low, high) = match paint.finish {
        Finish::Siding => (0.84, 1.05),
        Finish::Brick => (0.78, 1.14),
        _ => (1.0, 1.0),
    };
    Coat {
        finish: paint.finish,
        color: linear(paint.color),
        tones: [low, high].map(|by| linear(shade(paint.color, by))),
        dye: {
            let dye = match scene.dye_of(paint.color) {
                None => [0.0, 0.0, 0.0],
                Some(Dye::Main) => [1.0, 0.0, 0.0],
                Some(Dye::Second) => [0.0, 1.0, 0.0],
                Some(Dye::Third) => [0.0, 0.0, 1.0],
            };
            let least = match shine {
                Shine::Lamp => 1.0,
                Shine::Window(level) => level,
                Shine::None | Shine::Panes(_) => 0.0,
            };
            dye.map(|it: f64| it.max(least))
        },
        panes: match shine {
            Shine::Panes(panes) => Some(panes),
            _ => None,
        },
    }
}

/// Writes all that Blender needs for a model, with the pictures to return to `folder`.
pub fn write(scene: &Scene, shots: &[Shot], folder: &Path, file: &Path) -> io::Result<()> {
    let mut paints: Vec<(Paint, Shine)> = Vec::new();
    let mut lawns = Vec::new();
    let mut parts: Vec<Shape> = Vec::new();
    let has_ground = scene.parts.iter().any(|it| it.is_flat);
    for (at, part) in scene.parts.iter().enumerate() {
        let mut shape = shape(part);
        // Where walls of two parts are at the very same place, both would be black.
        shape.grow((at % 25) as f64 * 2e-5);
        if !part.is_flat && has_ground {
            shape.stand();
        }
        match &part.skin {
            Skin::Plain(paint) => {
                let picture = shots[0].picture;
                let paint = (*paint, shine(part, *paint, picture.sheet, picture.slot));
                let known = paints.iter().position(|it| *it == paint);
                shape.paint = Some(known.unwrap_or_else(|| {
                    paints.push(paint);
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
        // Blender is faster with fewer parts.
        let same = parts.iter_mut().find(|it| shape.is_like(it));
        match same {
            Some(same) => same.take_in(shape),
            None => parts.push(shape),
        }
    }
    let job = Job {
        paints: paints.into_iter().map(|it| coat(scene, it)).collect(),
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
        let catalog = Catalog::rich();
        let sheets = [
            Sheet::Homes,
            Sheet::Shops,
            Sheet::Flora,
            Sheet::Cars,
            Sheet::Lots,
            Sheet::Shadows,
            Sheet::Midrise,
            Sheet::Workshops,
            Sheet::Factories,
            Sheet::Towers,
            Sheet::Offices,
            Sheet::Public,
            Sheet::Sites,
            Sheet::Yards,
            Sheet::Shades,
            Sheet::Traffic,
            Sheet::Fleet,
            Sheet::People,
            Sheet::MoreHomes,
            Sheet::MoreShops,
            Sheet::MoreMidrise,
            Sheet::MoreWorkshops,
            Sheet::MoreFactories,
            Sheet::MoreTowers,
            Sheet::MoreOffices,
            Sheet::MoreLots,
            Sheet::MoreShades,
            Sheet::Landmarks,
        ];
        let mut taken = Vec::new();
        for model in models(&catalog) {
            taken.extend(
                shots(&model, &sheets, false)
                    .into_iter()
                    .map(|it| it.picture),
            );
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
            let each = 1 + usize::from(sheet.moves()) + usize::from(sheet.dyes().is_some());
            assert_eq!(slots.len(), count * each, "{sheet:?}");
            slots.dedup();
            assert!(slots.into_iter().eq(0..count), "{sheet:?}");
        }
    }

    #[test]
    fn some_windows_are_lit_at_night() {
        for sheet in [Sheet::Homes, Sheet::Towers, Sheet::Offices] {
            let all = models(&Catalog::rich());
            let mut has_dark = false;
            for model in all.iter().filter(|it| it.picture.sheet == sheet) {
                let scene = model.build();
                let shines = scene.parts.iter().filter_map(|part| match part.skin {
                    Skin::Plain(paint) if paint.finish == Finish::Glass => {
                        Some((paint, shine(part, paint, sheet, 0)))
                    }
                    _ => None,
                });
                let (lit, dark): (Vec<_>, Vec<_>) = shines.partition(|it| it.1 != Shine::None);
                assert!(!lit.is_empty(), "{model:?}");
                assert!(lit.iter().all(|it| !UNLIT.contains(&it.0.color)));
                has_dark |= !dark.is_empty();
            }
            assert!(has_dark, "{sheet:?}");
        }
    }

    /// How long, wide and high all parts together are.
    fn size(parts: &[crate::scene::Part]) -> [f64; 3] {
        let corners = || parts.iter().flat_map(|it| &it.corners);
        [|it: &Spot| it.0, |it: &Spot| it.1, |it: &Spot| it.2].map(|along| {
            let ends = corners().map(along).fold((f64::MAX, f64::MIN), |ends, it| {
                (ends.0.min(it), ends.1.max(it))
            });
            ends.1 - ends.0
        })
    }

    #[test]
    fn all_things_have_the_same_scale() {
        use prism_game::scene::extras::{PERSON, VEHICLE};

        let all = models(&Catalog::rich());
        let named = |name: &str| {
            let found = all.iter().find(|it| it.name.starts_with(name));
            size(&found.expect("it is on a sheet").build().parts)
        };
        let person = named("person_0_0")[2] * PERSON;
        let mut low = Vec::new();
        for model in &all {
            let doors = model.build().doors;
            for door in doors.into_iter().filter(|it| !(person..0.17).contains(it)) {
                low.push((model.name.clone(), model.style, door));
            }
        }
        assert!(low.is_empty(), "people of {person} at doors: {low:?}");

        let mut yard = Scene::default();
        crate::blocks::trailer(&mut yard, (0.0, 0.0), 0.0, 0, Some(0));
        let truck = size(&yard.parts);
        for car in all.iter().filter(|it| it.name.starts_with("car_")) {
            let [length, width, height] = size(&car.build().parts).map(|it| it * VEHICLE);
            // A person is 1.75 meters high, or a little less than that share of a car.
            assert!(
                length > 1.4 * person && length < 3.2 * person,
                "{car:?} {length}"
            );
            assert!(height < 1.1 * person, "{car:?}");
            // Two of them fit on the asphalt of a small street, which is 0.55 wide.
            assert!(width < 0.55 / 2.0 * 0.7, "{car:?}");
            assert!(truck[0] > length && truck[2] > height, "{car:?}");
        }
    }

    #[test]
    fn raising_a_building_only_lifts_what_keeps_its_size() {
        let mut scene = Scene::default();
        scene.cuboid((0.0, 0.1), (0.0, 0.1), (0.0, 0.2), 0, 0.0);
        scene.cuboid((0.0, 0.1), (0.0, 0.1), (0.2, 0.25), 0, 0.0);
        scene.keep(1);
        scene.raise(1.5);
        let ends = |at: usize| {
            let ups = scene.parts[at].corners.iter().map(|it| it.2);
            ups.fold((f64::MAX, f64::MIN), |it, up| (it.0.min(up), it.1.max(up)))
        };
        let close = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-9;
        assert!(close(ends(0), (0.0, 0.3)), "{:?}", ends(0));
        assert!(close(ends(1), (0.3, 0.35)), "{:?}", ends(1));
    }

    #[test]
    fn models_are_the_same_each_time_and_stay_near_their_cell() {
        for model in models(&Catalog::rich()) {
            let (one, other) = (model.build(), model.build());
            assert!(!one.parts.is_empty(), "{model:?}");
            assert_eq!(one.parts.len(), other.parts.len(), "{model:?}");
            for (part, same) in one.parts.iter().zip(&other.parts) {
                assert_eq!(part.corners, same.corners, "{model:?}");
                for &Spot(x, y, z) in &part.corners {
                    assert!(x.is_finite() && y.is_finite() && z.is_finite(), "{model:?}");
                    assert!(
                        x.abs().max(y.abs()) < 0.75 && z < 1.95,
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
    fn styles_of_a_form_share_their_yard_and_shadow() {
        let all = models(&Catalog::rich());
        for model in all.iter().filter(|it| !it.picture.is_first_of_form()) {
            let first = all.iter().find(|it| {
                it.name == model.name
                    && it.picture.is_first_of_form()
                    && it.style % 2 == model.style % 2
            });
            let first = first.expect("each form has a first style");
            assert_eq!(first.picture.lot(), model.picture.lot());
            assert_eq!(first.picture.shadow(), model.picture.shadow());
            let (one, other) = (first.build(), model.build());
            assert_eq!(one.parts.len(), other.parts.len(), "{model:?}");
            for (part, same) in one.parts.iter().zip(&other.parts) {
                assert_eq!(part.corners, same.corners, "{model:?}");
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
