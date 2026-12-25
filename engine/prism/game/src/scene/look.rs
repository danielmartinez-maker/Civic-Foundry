//! What makes two things of the same shape look different: the colors of their walls, roofs
//! and accents, and for plants their leaves and size. Only this game has it. All of it follows
//! from the name of a thing, so that it looks the same each time.

use super::art::{Kind, Model, Picture, Sheet, visual_hash};
use super::camera::Point;
use super::extras::{BODIES, FLEET, VEHICLE_ANGLES};

/// A color for something that was modeled in a light gray.
const fn paint(rgb: u32) -> Color {
    Color {
        rgb,
        is_tint: false,
    }
}

/// A color for something that was modeled in another one, which only keeps how light it is.
const fn tint(rgb: u32) -> Color {
    Color { rgb, is_tint: true }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub rgb: u32,
    pub is_tint: bool,
}

impl Color {
    /// What the lightness of a dyed part is multiplied with for red, green and blue.
    pub fn factor(self) -> [f32; 3] {
        // How light the gray of undyed models is on the map.
        const GRAY: f32 = 0.84;
        let [_, red, green, blue] = self.rgb.to_be_bytes();
        let rgb = [red, green, blue].map(|it| f32::from(it) / 255.0);
        let lightness = rgb[0] * 0.3 + rgb[1] * 0.59 + rgb[2] * 0.11;
        let whole = if self.is_tint {
            // Dark walls stay darker than light ones.
            lightness * 0.7 + GRAY * 0.3
        } else {
            GRAY
        };
        rgb.map(|it| it / whole)
    }
}

/// Of walls: plaster and wood, then bricks and strong colors.
const WALLS: [u32; 20] = [
    0xf3_ead6, 0xa9_c4d6, 0xf0_cf8a, 0xc9_d8b0, 0xe8_b49a, 0xf6_f3ec, 0x8f_b0ac, 0xdc_c7e0,
    0xd9_d3c4, 0xe7_9a7c, 0xb8_6450, 0xc9_8f6a, 0x8f_6a5c, 0x7d_93b5, 0xd8_b45e, 0x86_9a72,
    0xe0_cdb4, 0xc5_cfd6, 0xd4_8c8c, 0xb7_a58c,
];
const ROOFS: [u32; 12] = [
    0x86_5648, 0x56_6578, 0x9a_6344, 0x65_6f60, 0x78_4d5a, 0xb8_5f47, 0x48_5865, 0x75_6680,
    0x94_7e65, 0x5f_4d47, 0x4f_7a78, 0xc0_7d4a,
];
const ACCENTS: [u32; 14] = [
    0xc9_4f3d, 0x2f_7f86, 0xe0_a13a, 0x3f_6fa8, 0x7a_5540, 0xd9_682f, 0xf2_c14e, 0x8b_4763,
    0x2f_7a58, 0x2c_5f80, 0x6b_56a5, 0xe8_8ba0, 0x5a_8f3d, 0xf4_efe2,
];
const GLASS: [u32; 9] = [
    0x6c_a6c8, 0x72_b0a6, 0x86_a2c8, 0x5a_90b0, 0x94_b4b0, 0xc9_a878, 0x8a_90a8, 0x5f_b0b8,
    0xa8_b8c4,
];
/// Of cars. The first ones are as frequent as on real streets.
const CARS: [u32; 24] = [
    0xf4_f4f0, 0x2a_2f36, 0xa2_abb2, 0x5b_646c, 0xcc_3a2d, 0x2f_6fb8, 0x1f_4a78, 0xe9_b93a,
    0x3b_8f7a, 0xe0_6b2c, 0x7f_b4d8, 0x7a_2f43, 0xe9_dcc0, 0x6a_8f4a, 0x8b_5fa8, 0xf0_8fa0,
    0x4f_c0b8, 0x9a_6a44, 0xb8_d060, 0x35_5a40, 0xd8_5a78, 0x5f_7fe0, 0xc8_a068, 0xf2_7a50,
];
const CLOTHES: [u32; 20] = [
    0xe8_4f3f, 0x2f_7fc8, 0xf2_c040, 0x3a_9a68, 0xf4_f2ea, 0x8a_54a8, 0xf0_8a34, 0x35_4a68,
    0xf0_90b0, 0x58_c0c0, 0x9a_3a48, 0xb8_c84a, 0x5a_5e66, 0xd8_b890, 0x4a_68d8, 0xe0_6888,
    0x2a_6a70, 0xc8_d8e8, 0xa0_7850, 0x74_b0e8,
];
const TROUSERS: [u32; 10] = [
    0x35_4f78, 0x2c_3038, 0x8a_7a62, 0x5a_6a78, 0xc8_b898, 0x6a_4a3a, 0x4a_6048, 0x8a_9ab0,
    0x9a_3f3f, 0xe8_e4d8,
];
const HAIR: [u32; 9] = [
    0x3a_2a22, 0x6a_4428, 0xa8_7038, 0xe0_b860, 0x22_2024, 0xb8_5030, 0xb0_aca8, 0x8a_5a3a,
    0xe8_e4dc,
];

/// All colors that anything can have. The first says that nothing changes.
pub fn palette() -> Vec<Color> {
    let mut all = vec![paint(0)];
    for family in Family::ALL {
        all.extend(family.colors());
    }
    all
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Walls,
    /// For models that have colors already.
    WallTints,
    Roofs,
    RoofTints,
    Accents,
    AccentTints,
    GlassTints,
    Glass,
    Cars,
    Clothes,
    Trousers,
    Hair,
}

impl Family {
    const ALL: [Self; 12] = [
        Self::Walls,
        Self::WallTints,
        Self::Roofs,
        Self::RoofTints,
        Self::Accents,
        Self::AccentTints,
        Self::GlassTints,
        Self::Glass,
        Self::Cars,
        Self::Clothes,
        Self::Trousers,
        Self::Hair,
    ];

    fn colors(self) -> Vec<Color> {
        let (all, is_tint): (&[u32], bool) = match self {
            Self::Walls => (&WALLS, false),
            Self::WallTints => (&WALLS, true),
            Self::Roofs => (&ROOFS, false),
            Self::RoofTints => (&ROOFS, true),
            Self::Accents => (&ACCENTS, false),
            Self::AccentTints => (&ACCENTS, true),
            Self::GlassTints => (&GLASS, true),
            Self::Glass => (&GLASS, false),
            Self::Cars => (&CARS, false),
            Self::Clothes => (&CLOTHES, false),
            Self::Trousers => (&TROUSERS, false),
            Self::Hair => (&HAIR, false),
        };
        let color = if is_tint { tint } else { paint };
        all.iter().map(|&rgb| color(rgb)).collect()
    }

    /// Where its first color is in the palette.
    fn first(self) -> usize {
        let before = Self::ALL.iter().take_while(|&&it| it != self);
        1 + before.map(|it| it.colors().len()).sum::<usize>()
    }

    /// One of its colors, by any number.
    fn pick(self, number: u32) -> u8 {
        let count = self.colors().len();
        u8::try_from(self.first() + number as usize % count).expect("the palette is small")
    }
}

/// The positions in the palette of the colors for the three parts that can be dyed. 0 leaves
/// one as it is.
pub type Dyes = [u8; 3];

pub const PLAIN: Dyes = [0; 3];

/// A different number for each use of the name of a thing.
fn draw(thing: &str, what: &str) -> u32 {
    visual_hash(&format!("{what}|{thing}"))
}

/// The colors of a building.
pub fn of_building(picture: Picture, thing: &str) -> Dyes {
    use Family::{AccentTints, Accents, Glass, GlassTints, RoofTints, Roofs, WallTints, Walls};
    let [wall, roof, accent] = ["wall", "roof", "accent"].map(|it| draw(thing, it));
    let designs = match picture.sheet {
        Sheet::Towers | Sheet::Offices => 3,
        _ => 1,
    };
    let design = picture.slot / 4 % designs;
    // Their walls are of glass.
    let is_glass = matches!((picture.sheet, design), (Sheet::Towers | Sheet::Offices, 2))
        || (picture.sheet == Sheet::Offices && design == 0);
    let families = if is_glass {
        [GlassTints, WallTints, AccentTints]
    } else if picture.sheet == Sheet::MoreOffices && matches!(picture.slot / 4, 0 | 2 | 4 | 7 | 9) {
        [Glass, Roofs, Accents]
    } else if picture.sheet == Sheet::Landmarks {
        // The colors of the club.
        return [0, 0, Accents.pick(accent)];
    } else if picture.sheet.is_extra() {
        [Walls, Roofs, Accents]
    } else if matches!(
        picture.sheet,
        Sheet::Midrise | Sheet::Towers | Sheet::Offices
    ) {
        // Second parts of these are other walls.
        [WallTints, WallTints, AccentTints]
    } else {
        [WallTints, RoofTints, AccentTints]
    };
    [
        families[0].pick(wall),
        families[1].pick(roof),
        families[2].pick(accent),
    ]
}

/// The shape of a private car.
pub fn car_body(thing: &str) -> usize {
    draw(thing, "body") as usize % BODIES.len()
}

/// The colors of a private car. Many are white, black or gray.
pub fn of_car(thing: &str) -> Dyes {
    let color = draw(thing, "paint");
    let paint = if color.is_multiple_of(3) {
        color / 3 % 4
    } else {
        color / 3
    };
    let second = draw(thing, "second paint");
    [Family::Cars.pick(paint), Family::Cars.pick(second), 0]
}

/// The colors of a vehicle from [`FLEET`] for the line or company that has it.
pub fn of_fleet(vehicle: usize, thing: &str) -> Dyes {
    let [main, second, third] = ["main", "second", "third"].map(|it| draw(thing, it));
    match FLEET[vehicle].1 {
        // Everyone has to know them.
        Model::FireEngine | Model::Police | Model::Ambulance => PLAIN,
        Model::Bus | Model::Brt | Model::Tram => [
            Family::Accents.pick(main),
            Family::Clothes.pick(second),
            Family::Walls.pick(third),
        ],
        _ => [
            Family::Cars.pick(main),
            Family::Clothes.pick(second),
            Family::Accents.pick(third),
        ],
    }
}

pub fn of_person(thing: &str) -> Dyes {
    [
        Family::Clothes.pick(draw(thing, "top")),
        Family::Trousers.pick(draw(thing, "trousers")),
        Family::Hair.pick(draw(thing, "hair")),
    ]
}

/// Helmets of builders.
pub fn of_worker(number: usize) -> Dyes {
    [0, 0, Family::Accents.pick([2, 13, 6, 3][number % 4])]
}

/// The leaves and the size of a plant.
pub fn of_plant(thing: &str) -> Look {
    const LEAVES: [u32; 6] = [
        0xff_ffff, 0xf4_ffe0, 0xe6_f6ff, 0xff_f0d0, 0xdf_ecd8, 0xff_fbea,
    ];
    let number = draw(thing, "growth");
    Look {
        tint: LEAVES[number as usize % LEAVES.len()],
        size: 0.82 + 0.07 * f64::from(number / 6 % 6),
        ..Look::PLAIN
    }
}

/// How a tile of the ground lies: mirrored to the side and up. Its edges fit all others.
pub fn of_ground(thing: &str) -> [bool; 2] {
    let number = draw(thing, "tile");
    [number & 1 == 1, number & 2 == 2]
}

/// What makes something on the map differ from others with the same picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dyes: Dyes,
    /// Multiplies all colors.
    pub tint: u32,
    pub size: f64,
}

impl Look {
    pub const PLAIN: Self = Self {
        dyes: PLAIN,
        tint: 0xff_ffff,
        size: 1.0,
    };

    pub fn dyed(dyes: Dyes) -> Self {
        Self {
            dyes,
            ..Self::PLAIN
        }
    }
}

/// How large street furniture and small places to play are drawn, in the order of their
/// pictures. Their models are larger than all around them, each by another share.
pub fn kit_size(kind: Kind, number: usize) -> f64 {
    match kind {
        // A planter, a bin and a bollard.
        Kind::Furniture => [0.5, 0.45, 0.42][number % 3],
        // They fill their cell, as other things do that players build.
        Kind::Park(_) => 1.35,
        // A picnic table, bars, bicycles, a trailhead and a dog run.
        _ => [0.5, 0.6, 0.52, 0.58, 0.75][number % 5],
    }
}

/// Of street furniture and small places to play.
pub fn of_kit(thing: &str) -> Dyes {
    [
        Family::AccentTints.pick(draw(thing, "metal")),
        Family::RoofTints.pick(draw(thing, "wood")),
        Family::Accents.pick(draw(thing, "accent")),
    ]
}

/// Asphalt of different age.
pub fn of_road(thing: &str) -> u32 {
    const SHADES: [u32; 6] = [
        0xff_ffff, 0xf6_f6f8, 0xff_fbf4, 0xee_eef0, 0xf8_f4ee, 0xf2_f5f8,
    ];
    SHADES[draw(thing, "asphalt") as usize % SHADES.len()]
}

/// How lush the grass is around a cell, from 0 to 1. Without steps between cells.
pub fn lushness(x: usize, y: usize) -> f64 {
    const PATCH: usize = 5;
    let corner = |dx: usize, dy: usize| {
        let number = ((x / PATCH + dx) as u32).wrapping_mul(0x9e37_79b9)
            ^ ((y / PATCH + dy) as u32).wrapping_mul(0x85eb_ca6b);
        let number = (number ^ (number >> 15)).wrapping_mul(0xc2b2_ae35);
        f64::from((number ^ (number >> 13)) % 1024) / 1023.0
    };
    let ease = |at: usize| {
        let share = (at % PATCH) as f64 / PATCH as f64;
        share * share * (3.0 - 2.0 * share)
    };
    let (right, down) = (ease(x), ease(y));
    let row = |dy| corner(0, dy) * (1.0 - right) + corner(1, dy) * right;
    row(0) * (1.0 - down) + row(1) * down
}

/// A picture as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub picture: Picture,
    pub at: Point,
    pub opacity: f64,
    /// Multiplies all colors.
    pub tint: u32,
    pub dyes: Dyes,
    pub size: f64,
    /// How much higher it is than it should be.
    pub stretch: f64,
    /// To the side, and up.
    pub is_mirrored: [bool; 2],
    pub cut: Cut,
}

/// Which part of a building is there, by the height above the ground at its walls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cut {
    Whole,
    Below(f64),
    Above(f64),
}

impl Shown {
    pub fn new(picture: Picture, at: Point) -> Self {
        Self {
            picture,
            at,
            opacity: 1.0,
            tint: 0xff_ffff,
            dyes: PLAIN,
            size: 1.0,
            stretch: 1.0,
            is_mirrored: [false; 2],
            cut: Cut::Whole,
        }
    }

    pub fn looking(self, Look { dyes, tint, size }: Look) -> Self {
        Self {
            dyes,
            tint,
            size,
            ..self
        }
    }

    pub fn dyed(self, dyes: Dyes) -> Self {
        Self { dyes, ..self }
    }

    pub fn cut(self, cut: Cut) -> Self {
        Self { cut, ..self }
    }
}

/// How many ways things of some kinds can look, for a comparison with the shared pictures.
pub fn count_cars() -> usize {
    BODIES.len() * CARS.len()
}

/// The vehicle that a picture of [`FLEET`] shows.
pub fn vehicle_of(picture: Picture) -> usize {
    picture.slot / VEHICLE_ANGLES
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use prism_city::parks::PARKS;

    use prism_city::building_types::Intensity::{High, Low, Medium};
    use prism_city::zones::ZoneKind::{Commercial, Industrial, Residential};

    use super::super::art::{Catalog, Kind, Plant, Sheet, sheet_height};
    use super::*;

    /// How much more there is to see than with the shared pictures alone.
    #[test]
    fn everything_comes_in_fifteen_times_as_many_looks() {
        let (shared, rich) = (Catalog::new(), Catalog::rich());
        let names: Vec<_> = (0..40_000).map(|it| format!("lot:{it}")).collect();
        for zone in [Residential, Commercial, Industrial] {
            for intensity in [Low, Medium, High] {
                let kind = Kind::Building(zone, intensity);
                let looks = names.iter().map(|name| {
                    let picture = rich.pick(kind, name);
                    let [wall, roof, _] = of_building(picture, name);
                    (picture.sheet as u8, picture.slot, wall, roof)
                });
                let looks: HashSet<_> = looks.collect();
                assert!(looks.len() >= 15 * shared.of(kind).len(), "{kind:?}");
            }
        }
        let cars: HashSet<_> = names
            .iter()
            .map(|it| (car_body(it), of_car(it)[0]))
            .collect();
        assert_eq!(cars.len(), count_cars());
        assert!(cars.len() >= 15 * 20);
        for kind in [Kind::Furniture, Kind::Recreation]
            .into_iter()
            .chain(PARKS.map(Kind::Park))
        {
            let looks = names
                .iter()
                .map(|it| (rich.pick(kind, it).slot, of_kit(it)[2]));
            let looks: HashSet<_> = looks.collect();
            assert!(looks.len() >= 14 * shared.of(kind).len(), "{kind:?}");
        }
        let people: HashSet<_> = names.iter().map(|it| of_person(it)).collect();
        assert!(people.len() >= 15 * 3);
        for plant in [Plant::Young, Plant::Mature, Plant::Shrub, Plant::Large] {
            let kind = Kind::Plant(plant);
            let looks = names.iter().map(|name| {
                let Look { tint, size, .. } = of_plant(name);
                (rich.pick(kind, name).slot, tint, (size * 100.0) as u32)
            });
            let looks: HashSet<_> = looks.collect();
            assert!(looks.len() >= 15 * shared.of(kind).len(), "{kind:?}");
        }
    }

    #[test]
    fn a_thing_looks_the_same_each_time() {
        let picture = Picture {
            sheet: Sheet::MoreHomes,
            slot: 0,
        };
        assert_eq!(of_building(picture, "a"), of_building(picture, "a"));
        assert_ne!(of_building(picture, "a"), of_building(picture, "b"));
        assert!(palette().len() < 200);
    }

    #[test]
    fn the_sheets_of_only_this_game_have_the_size_of_their_pictures() {
        let rich = Catalog::rich();
        let size = |name: &str| {
            let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/rendered/");
            let png = std::fs::read(format!("{folder}{name}.png")).expect(name);
            assert!(png.len() < 5_000_000, "{name}");
            let number =
                |at: usize| u32::from_be_bytes([0, 1, 2, 3].map(|it| png[at + it])) as usize;
            [number(16), number(20)]
        };
        for sheet in Sheet::ALL {
            let layout = sheet.layout();
            let whole = [layout.columns * layout.width, sheet_height(&rich, sheet)];
            assert!(
                whole.iter().all(|&it| it <= 4096),
                "{} {whole:?}",
                sheet.name()
            );
            if sheet.is_extra() {
                assert_eq!(size(sheet.name()), whole, "{}", sheet.name());
            }
            if let Some(dyes) = sheet.dyes() {
                // Large pictures do not need all of their pixels for that.
                let step = if sheet.moves() { 1 } else { 2 };
                assert_eq!(size(dyes), whole.map(|it| it / step), "{dyes}");
            }
        }
    }
}
