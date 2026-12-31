//! The pictures of the city and where they are on the sheets.

use prism_city::building_types::Intensity;
use prism_city::hotels::HotelKind;
use prism_city::parks::ParkKind;
use prism_city::roads::RoadKind;
use prism_city::services::ServiceKind;
use prism_city::signals::Control;
use prism_city::utilities::UtilityKind;
use prism_city::zones::ZoneKind;
use prism_domain::cadastre::id_order::id_key;
use prism_domain::transit::DepotKind;
use prism_domain::world::types::Biome;

use super::extras::{self, first_lot};

/// How large pictures are shown without zoom that were drawn while the game was built, and
/// what is drawn on top of them.
pub const SCALE: f64 = 0.5;
/// The same for pictures that were rendered with Blender, which have more details.
const RENDERED: f64 = 1.0 / 3.0;
/// The same for shadows, which are soft.
const SOFT: f64 = 1.0 / 1.5;

/// Everything is drawn in this many styles.
pub const STYLES: usize = 10;

/// A sheet of pictures of the same size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Terrain,
    Roads,
    Utilities,
    Vehicles,
    Ground,
    Streets,
    Homes,
    Shops,
    Flora,
    Cars,
    Lots,
    Shadows,
    Midrise,
    Workshops,
    Factories,
    Towers,
    Offices,
    Public,
    Sites,
    /// What is below the buildings of the sheets from `Midrise` on.
    Yards,
    Shades,
    /// From here on, only this game has them. See `extras.rs`.
    Traffic,
    Fleet,
    People,
    MoreHomes,
    MoreShops,
    MoreMidrise,
    MoreWorkshops,
    MoreFactories,
    MoreTowers,
    MoreOffices,
    MoreLots,
    MoreShades,
    Avenues,
    Nature,
    /// What a city has only one of.
    Landmarks,
}

/// How pictures lie on a sheet, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub columns: usize,
    pub width: usize,
    pub height: usize,
    /// The point of a picture that goes on the middle of its cell.
    pub anchor: (usize, usize),
    /// How large it is shown without zoom.
    pub scale: f64,
}

const fn layout(columns: usize, size: (usize, usize), anchor: (usize, usize)) -> Layout {
    Layout {
        columns,
        width: size.0,
        height: size.1,
        anchor,
        scale: SCALE,
    }
}

impl Sheet {
    pub const ALL: [Self; 36] = [
        Self::Terrain,
        Self::Roads,
        Self::Utilities,
        Self::Vehicles,
        Self::Ground,
        Self::Streets,
        Self::Homes,
        Self::Shops,
        Self::Flora,
        Self::Cars,
        Self::Lots,
        Self::Shadows,
        Self::Midrise,
        Self::Workshops,
        Self::Factories,
        Self::Towers,
        Self::Offices,
        Self::Public,
        Self::Sites,
        Self::Yards,
        Self::Shades,
        Self::Traffic,
        Self::Fleet,
        Self::People,
        Self::MoreHomes,
        Self::MoreShops,
        Self::MoreMidrise,
        Self::MoreWorkshops,
        Self::MoreFactories,
        Self::MoreTowers,
        Self::MoreOffices,
        Self::MoreLots,
        Self::MoreShades,
        Self::Avenues,
        Self::Nature,
        Self::Landmarks,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Terrain => "terrain",
            Self::Roads => "roads",
            Self::Utilities => "utilities",
            Self::Vehicles => "vehicles",
            Self::Ground => "ground",
            Self::Streets => "streets",
            Self::Homes => "homes",
            Self::Shops => "shops",
            Self::Flora => "flora",
            Self::Cars => "cars",
            Self::Lots => "lots",
            Self::Shadows => "shadows",
            Self::Midrise => "midrise",
            Self::Workshops => "workshops",
            Self::Factories => "factories",
            Self::Towers => "towers",
            Self::Offices => "offices",
            Self::Public => "public",
            Self::Sites => "sites",
            Self::Yards => "yards",
            Self::Shades => "shades",
            Self::Traffic => "traffic",
            Self::Fleet => "fleet",
            Self::People => "people",
            Self::MoreHomes => "morehomes",
            Self::MoreShops => "moreshops",
            Self::MoreMidrise => "moremidrise",
            Self::MoreWorkshops => "moreworkshops",
            Self::MoreFactories => "morefactories",
            Self::MoreTowers => "moretowers",
            Self::MoreOffices => "moreoffices",
            Self::MoreLots => "morelots",
            Self::MoreShades => "moreshades",
            Self::Avenues => "avenues",
            Self::Nature => "nature",
            Self::Landmarks => "landmarks",
        }
    }

    /// The name of the sheet that says which parts of its pictures can be dyed: red for walls
    /// and other main parts, green for roofs and blue for accents.
    pub fn dyes(self) -> Option<&'static str> {
        Some(match self {
            Self::Homes => "homesdyes",
            Self::Shops => "shopsdyes",
            Self::Midrise => "midrisedyes",
            Self::Workshops => "workshopsdyes",
            Self::Factories => "factoriesdyes",
            Self::Towers => "towersdyes",
            Self::Offices => "officesdyes",
            Self::Public => "publicdyes",
            Self::Flora => "floradyes",
            Self::Traffic => "trafficdyes",
            Self::Fleet => "fleetdyes",
            Self::People => "peopledyes",
            Self::MoreHomes => "morehomesdyes",
            Self::MoreShops => "moreshopsdyes",
            Self::MoreMidrise => "moremidrisedyes",
            Self::MoreWorkshops => "moreworkshopsdyes",
            Self::MoreFactories => "morefactoriesdyes",
            Self::MoreTowers => "moretowersdyes",
            Self::MoreOffices => "moreofficesdyes",
            Self::Landmarks => "landmarksdyes",
            _ => return None,
        })
    }

    /// Whether only this game has it.
    pub fn is_extra(self) -> bool {
        self as usize >= Self::Traffic as usize
    }

    /// Whether something is built on its pictures.
    pub fn has_buildings(self) -> bool {
        let is_shared = matches!(
            self,
            Self::Homes
                | Self::Shops
                | Self::Midrise
                | Self::Workshops
                | Self::Factories
                | Self::Towers
                | Self::Offices
                | Self::Public
                | Self::Sites
        );
        is_shared || extras::first_lot(self).is_some()
    }

    /// Whether its pictures carry their shadow with them, as they move.
    pub fn moves(self) -> bool {
        matches!(
            self,
            Self::Cars | Self::Traffic | Self::Fleet | Self::People
        )
    }

    pub fn layout(self) -> Layout {
        const FLAT: (usize, usize) = (128, 64);
        const TALL: (usize, usize) = (128, 192);
        let rendered = |size, anchor, scale| Layout {
            scale,
            ..layout(20, size, anchor)
        };
        match self {
            Self::Terrain => layout(8, FLAT, (64, 32)),
            Self::Roads => layout(16, FLAT, (64, 32)),
            Self::Utilities => layout(8, TALL, (64, 160)),
            Self::Vehicles => layout(48, (80, 64), (40, 43)),
            Self::Ground | Self::Streets | Self::Lots | Self::Yards | Self::MoreLots => {
                rendered((198, 102), (99, 51), RENDERED)
            }
            Self::Avenues | Self::Nature => Layout {
                columns: 16,
                ..rendered((198, 102), (99, 51), RENDERED)
            },
            Self::Homes | Self::Shops | Self::MoreHomes | Self::MoreShops => {
                rendered((192, 192), (96, 138), RENDERED)
            }
            Self::Flora => rendered((144, 192), (72, 156), RENDERED),
            Self::Cars => rendered((120, 96), (60, 64), RENDERED),
            Self::Shadows => Layout {
                columns: 27,
                ..rendered((144, 72), (51, 45), SOFT)
            },
            Self::Midrise
            | Self::Workshops
            | Self::Public
            | Self::MoreMidrise
            | Self::MoreWorkshops => rendered((192, 228), (96, 174), RENDERED),
            Self::Landmarks => Layout {
                columns: 4,
                ..rendered((192, 228), (96, 174), RENDERED)
            },
            Self::Factories | Self::MoreFactories => rendered((192, 276), (96, 222), RENDERED),
            Self::Towers | Self::Offices | Self::Sites | Self::MoreTowers | Self::MoreOffices => {
                rendered((192, 336), (96, 282), RENDERED)
            }
            Self::Shades | Self::MoreShades => Layout {
                columns: 18,
                ..rendered((222, 84), (51, 54), SOFT)
            },
            Self::Traffic => Layout {
                columns: 32,
                ..rendered((102, 78), (51, 48), RENDERED)
            },
            Self::Fleet => Layout {
                columns: 16,
                ..rendered((174, 126), (87, 81), RENDERED)
            },
            Self::People => Layout {
                columns: 64,
                ..rendered((54, 54), (21, 42), RENDERED)
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Site,
    Foundation,
    Structure,
    Facade,
}

impl Stage {
    pub const ALL: [Self; 4] = [Self::Site, Self::Foundation, Self::Structure, Self::Facade];

    fn name(self) -> &'static str {
        match self {
            Self::Site => "site",
            Self::Foundation => "foundation",
            Self::Structure => "structure",
            Self::Facade => "facade",
        }
    }

    /// How far a building is after some share of its construction.
    pub fn at(progress: f64) -> Self {
        if progress < 0.15 {
            Self::Site
        } else if progress < 0.35 {
            Self::Foundation
        } else if progress < 0.7 {
            Self::Structure
        } else {
            Self::Facade
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Civic {
    Service(ServiceKind),
    Depot(DepotKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Control(Control),
    MinorCrash,
    SevereCrash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plant {
    Young,
    Mature,
    Shrub,
    Large,
}

/// Pictures that a thing can look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ground(Biome),
    Building(ZoneKind, Intensity),
    Site(Intensity, Stage),
    Civic(Civic),
    Utility(UtilityKind),
    Marker(Marker),
    Plant(Plant),
    Furniture,
    /// Small things to do beside streets, which nobody built.
    Recreation,
    Park(ParkKind),
    Hotel(HotelKind),
    /// Only the whole set has one.
    Stadium,
    /// Only the whole set has one.
    College,
    /// Only the whole set has them.
    Library,
    /// Only the whole set has them.
    WindPark,
    /// Only the whole set has them.
    SolarPark,
}

/// A picture on a sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picture {
    pub sheet: Sheet,
    /// Row after row.
    pub slot: usize,
}

impl Picture {
    const fn new(sheet: Sheet, slot: usize) -> Self {
        Self { sheet, slot }
    }

    /// The left and top edge on the sheet, in pixels.
    pub fn corner(self) -> (usize, usize) {
        let Layout {
            columns,
            width,
            height,
            ..
        } = self.sheet.layout();
        (self.slot % columns * width, self.slot / columns * height)
    }

    /// A building as seen from one of its four sides, where there are pictures of them.
    pub fn seen_from(self, side: usize) -> Self {
        match self.sheet {
            Sheet::Homes | Sheet::Shops => Self::new(self.sheet, self.slot / 4 * 4 + side),
            sheet if first_lot(sheet).is_some() => Self::new(sheet, self.slot / 4 * 4 + side),
            sheet if group(sheet).is_some_and(|(it, _)| it.sides == 4) => {
                Self::new(sheet, self.slot / 4 * 4 + side)
            }
            _ => self,
        }
    }

    /// The garden or yard around a building.
    pub fn lot(self) -> Option<Self> {
        match self.sheet {
            Sheet::Homes => Some(Self::new(Sheet::Lots, self.slot)),
            Sheet::Shops => Some(Self::new(Sheet::Lots, HOUSES + self.slot)),
            sheet => match first_lot(sheet) {
                Some(first) => Some(Self::new(Sheet::MoreLots, first + self.slot)),
                None => Some(Self::new(Sheet::Yards, self.shared_slot()?)),
            },
        }
    }

    pub fn shadow(self) -> Option<Self> {
        match self.sheet {
            Sheet::Homes => Some(Self::new(Sheet::Shadows, self.slot)),
            Sheet::Shops => Some(Self::new(Sheet::Shadows, HOUSES + self.slot)),
            Sheet::Flora => Some(Self::new(Sheet::Shadows, 2 * HOUSES + self.slot)),
            sheet => match first_lot(sheet) {
                Some(first) => Some(Self::new(Sheet::MoreShades, first + self.slot)),
                None => Some(Self::new(Sheet::Shades, self.shared_slot()?)),
            },
        }
    }

    /// Where on `Yards` and `Shades` the ones of a large building are. Its styles have two
    /// forms in turn, and those of the same form differ in color only.
    fn shared_slot(self) -> Option<usize> {
        let (group, first) = group(self.sheet)?;
        let each = group.designs * group.sides;
        Some(first + self.slot % (FORMS * each))
    }

    /// Whether it is of the first style that has its yard and its shadow.
    pub fn is_first_of_form(self) -> bool {
        group(self.sheet).is_none_or(|(it, _)| self.slot < FORMS * it.designs * it.sides)
    }
}

const FORMS: usize = 2;

/// A sheet of buildings that share yards and shadows.
struct Group {
    sheet: Sheet,
    designs: usize,
    sides: usize,
    styles: usize,
}

const fn of_group(sheet: Sheet, designs: usize, sides: usize, styles: usize) -> Group {
    Group {
        sheet,
        designs,
        sides,
        styles,
    }
}

const GROUPS: [Group; 7] = [
    of_group(Sheet::Midrise, 6, 4, 5),
    of_group(Sheet::Workshops, 6, 4, 5),
    of_group(Sheet::Factories, 3, 4, 5),
    of_group(Sheet::Towers, 3, 4, 5),
    of_group(Sheet::Offices, 3, 4, 5),
    of_group(Sheet::Public, 12, 4, 2),
    of_group(Sheet::Sites, 12, 1, 5),
];

/// The group of a sheet, with how many yards those before it have.
fn group(sheet: Sheet) -> Option<(&'static Group, usize)> {
    let mut first = 0;
    for group in &GROUPS {
        if group.sheet == sheet {
            return Some((group, first));
        }
        first += FORMS * group.designs * group.sides;
    }
    None
}

/// How many styles the buildings of a sheet come in.
fn styles_of(sheet: Sheet) -> usize {
    group(sheet).map_or(STYLES, |(it, _)| it.styles)
}

/// How many designs of homes and of shops there are in each style.
const DESIGNS: usize = 3;
/// How many pictures of homes and of shops there are.
const HOUSES: usize = STYLES * DESIGNS * 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub picture: Picture,
}

const GROUND: [(Biome, &str); 4] = [
    (Biome::Grass, "grass"),
    (Biome::Forest, "forest"),
    (Biome::Rock, "rock"),
    (Biome::Water, "water"),
];

pub(super) fn ground_name(biome: Biome) -> &'static str {
    let mut all = GROUND.iter();
    all.find(|(it, _)| *it == biome).expect("all are listed").1
}

const ROAD_TYPES: [&str; 4] = ["local", "collector", "arterial", "highway"];

use Intensity::{High, Low, Medium};
use ZoneKind::{Commercial, Industrial, Residential};

const BUILDINGS: [(&str, ZoneKind, Intensity); 27] = [
    ("res_low_detached_01", Residential, Low),
    ("res_low_detached_02", Residential, Low),
    ("res_low_detached_03", Residential, Low),
    ("res_mid_rowhouse_01", Residential, Medium),
    ("res_mid_walkup_01", Residential, Medium),
    ("res_mid_courtyard_01", Residential, Medium),
    ("res_high_slab_01", Residential, High),
    ("res_high_podium_01", Residential, High),
    ("res_high_tower_01", Residential, High),
    ("com_low_corner_01", Commercial, Low),
    ("com_low_strip_01", Commercial, Low),
    ("com_low_office_01", Commercial, Low),
    ("com_mid_block_01", Commercial, Medium),
    ("com_mid_office_01", Commercial, Medium),
    ("com_mid_hotel_01", Commercial, Medium),
    ("com_high_office_01", Commercial, High),
    ("com_high_hotel_01", Commercial, High),
    ("com_high_corporate_01", Commercial, High),
    ("ind_low_workshop_01", Industrial, Low),
    ("ind_low_repair_01", Industrial, Low),
    ("ind_low_warehouse_01", Industrial, Low),
    ("ind_mid_distribution_01", Industrial, Medium),
    ("ind_mid_logistics_01", Industrial, Medium),
    ("ind_mid_factory_01", Industrial, Medium),
    ("ind_high_plant_01", Industrial, High),
    ("ind_high_processing_01", Industrial, High),
    ("ind_high_manufacturing_01", Industrial, High),
];

const INTENSITIES: [(Intensity, &str); 3] = [(Low, "low"), (Medium, "medium"), (High, "high")];

const CIVIC: [(&str, Civic); 9] = [
    ("fire_station", Civic::Service(ServiceKind::FireStation)),
    ("police_station", Civic::Service(ServiceKind::PoliceStation)),
    ("clinic", Civic::Service(ServiceKind::Clinic)),
    (
        "elementary_school",
        Civic::Service(ServiceKind::ElementarySchool),
    ),
    ("landfill", Civic::Service(ServiceKind::Landfill)),
    (
        "recycling_center",
        Civic::Service(ServiceKind::RecyclingCenter),
    ),
    ("hospital", Civic::Service(ServiceKind::Hospital)),
    ("bus_depot", Civic::Depot(DepotKind::BusDepot)),
    ("rail_yard", Civic::Depot(DepotKind::RailYard)),
];

const UTILITIES: [(&str, UtilityKind); 3] = [
    ("utility_power_01", UtilityKind::Power),
    ("utility_water_01", UtilityKind::Water),
    ("utility_landfill_01", UtilityKind::Landfill),
];

const MARKERS: [(&str, Kind); 4] = [
    (
        "transport_signal_01",
        Kind::Marker(Marker::Control(Control::Signal)),
    ),
    (
        "transport_stop_01",
        Kind::Marker(Marker::Control(Control::Stop)),
    ),
    ("transport_crash_minor_01", Kind::Marker(Marker::MinorCrash)),
    (
        "transport_crash_severe_01",
        Kind::Marker(Marker::SevereCrash),
    ),
];

const PLANTS: [(&str, Plant); 9] = [
    ("tree_street_young_01", Plant::Young),
    ("tree_street_young_02", Plant::Young),
    ("tree_street_mature_01", Plant::Mature),
    ("tree_street_mature_02", Plant::Mature),
    ("tree_large_01", Plant::Large),
    ("tree_large_02", Plant::Large),
    ("tree_large_03", Plant::Large),
    ("shrub_01", Plant::Shrub),
    ("shrub_02", Plant::Shrub),
];

const FURNITURE: [&str; 3] = ["planter", "recycling", "bollard"];

/// Parks look like what they are, so that nothing else may look like one.
const RECREATION: [(&str, Kind); 8] = [
    ("playground", Kind::Park(ParkKind::Playground)),
    ("picnic", Kind::Recreation),
    ("court", Kind::Park(ParkKind::SportsCourt)),
    ("fitness", Kind::Recreation),
    ("bike-parking", Kind::Recreation),
    ("trailhead", Kind::Recreation),
    ("pocket-park", Kind::Park(ParkKind::PocketPark)),
    ("dog-run", Kind::Recreation),
];
const RECREATION_STYLES: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Sedan,
    Suv,
    DeliveryVan,
    BoxTruck,
    FreightTruck,
    Bus,
    Brt,
    Tram,
    FireEngine,
    Police,
    Ambulance,
    GarbageTruck,
}

const MODELS: [&str; 12] = [
    "sedan",
    "suv",
    "delivery_van",
    "box_truck",
    "freight_truck",
    "bus",
    "brt",
    "tram",
    "fire_engine",
    "police",
    "ambulance",
    "garbage_truck",
];
/// How many ways people on foot or bicycles are dressed.
pub const OUTFITS: usize = 3;
pub const POSES: usize = 10;

/// The name of a picture in one of the styles.
fn styled(base: &str, style: usize) -> String {
    if style == 0 {
        base.to_owned()
    } else {
        format!("{base}_v{:02}", style + 1)
    }
}

/// The road with these sides open, one bit for each, from the north to the west.
pub fn road(kind: RoadKind, sides: u32, style: usize) -> Picture {
    let kind = match kind {
        RoadKind::Local => 0,
        RoadKind::Collector => 1,
        RoadKind::Arterial => 2,
    };
    road_picture(kind, sides as usize, style)
}

/// By the position in [`ROAD_TYPES`].
fn road_picture(kind: usize, sides: usize, style: usize) -> Picture {
    if kind < 2 {
        Picture::new(Sheet::Streets, (style * 2 + kind) * 16 + sides)
    } else {
        Picture::new(Sheet::Roads, (style * ROAD_TYPES.len() + kind) * 16 + sides)
    }
}

/// A vehicle seen from one of four sides.
pub fn vehicle(model: Model, style: usize, side: usize) -> Picture {
    vehicle_picture(model as usize, style, side)
}

/// By the position in [`MODELS`].
fn vehicle_picture(model: usize, style: usize, side: usize) -> Picture {
    if model < 2 {
        Picture::new(Sheet::Cars, (style * 2 + model) * 4 + side)
    } else {
        Picture::new(Sheet::Vehicles, (style * MODELS.len() + model) * 4 + side)
    }
}

/// Someone in the street in one of the poses of a step.
pub fn walker(is_cycling: bool, outfit: usize, pose: usize, side: usize) -> Picture {
    let vehicles = STYLES * MODELS.len() * 4;
    let family = (outfit * 2 + usize::from(is_cycling)) * POSES + pose;
    Picture::new(Sheet::Vehicles, vehicles + family * 4 + side)
}

/// All pictures, with their names.
#[derive(Clone, Debug)]
pub struct Catalog {
    entries: Vec<Entry>,
    /// The pictures for each kind of thing, by their names.
    kinds: Vec<(Kind, Vec<Picture>)>,
    is_rich: bool,
    /// How many pixels of the picture buildings are high, by sheet and slot. Measured by
    /// `prism-art`.
    heights: Vec<(&'static str, Vec<u16>)>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self::new()
    }
}

/// The lots, and then the shadows, of all pictures that have one.
fn below(all: &[(Option<Kind>, Entry)]) -> Vec<(Option<Kind>, Entry)> {
    let on = |sheet: Sheet| all.iter().filter(move |(_, it)| it.picture.sheet == sheet);
    let of = |sheets: &[Sheet], what: &str, below: fn(Picture) -> Option<Picture>| {
        let above = sheets.iter().flat_map(|&sheet| on(sheet));
        let first = above.filter(|(_, it)| it.picture.is_first_of_form());
        let entries = first.filter_map(|(_, Entry { name, picture })| {
            let name = format!("{what}_{name}");
            let picture = below(*picture)?;
            Some((None, Entry { name, picture }))
        });
        entries.collect::<Vec<_>>()
    };
    let mut entries = of(&[Sheet::Homes, Sheet::Shops], "lot", Picture::lot);
    let shaded = [Sheet::Homes, Sheet::Shops, Sheet::Flora];
    entries.extend(of(&shaded, "shadow", Picture::shadow));
    let large = GROUPS.map(|it| it.sheet);
    entries.extend(of(&large, "lot", Picture::lot));
    entries.extend(of(&large, "shadow", Picture::shadow));
    entries
}

impl Catalog {
    /// The first set of pictures, without what `extras` adds.
    pub fn new() -> Self {
        Self::sorted(Self::shared(), false)
    }

    /// Everything, as players see it.
    pub fn rich() -> Self {
        let mut all = Self::shared();
        all.extend(extras::entries());
        Self::sorted(all, true)
    }

    /// Whether it has more than the first set.
    pub fn is_rich(&self) -> bool {
        self.is_rich
    }

    fn shared() -> Vec<(Option<Kind>, Entry)> {
        let mut all: Vec<(Option<Kind>, Entry)> = Vec::new();
        let mut add = |kind: Option<Kind>, name: String, picture: Picture| {
            all.push((kind, Entry { name, picture }));
        };
        for style in 0..STYLES {
            for (at, (biome, name)) in GROUND.into_iter().enumerate() {
                for twin in 0..2 {
                    let number = style * 2 + twin;
                    let name = format!("terrain_{name}_{:02}", number + 1);
                    let picture = match biome {
                        Biome::Grass => Picture::new(Sheet::Ground, number),
                        Biome::Forest => Picture::new(Sheet::Ground, STYLES * 2 + number),
                        Biome::Rock | Biome::Water => {
                            Picture::new(Sheet::Terrain, (style * GROUND.len() + at) * 2 + twin)
                        }
                    };
                    add(Some(Kind::Ground(biome)), name, picture);
                }
            }
        }
        for style in 0..STYLES {
            for (at, kind) in ROAD_TYPES.into_iter().enumerate() {
                for mask in 0..16 {
                    let name = styled(&format!("road_{kind}_mask_{mask:02}"), style);
                    add(None, name, road_picture(at, mask, style));
                }
            }
        }
        let turnless = |name: &str, style| styled(name, style) + "_o0";
        for style in 0..STYLES {
            for (at, (name, zone, intensity)) in BUILDINGS.into_iter().enumerate() {
                // What looks like a hotel is one.
                let kind = match name {
                    "com_mid_hotel_01" => Kind::Hotel(HotelKind::Hotel),
                    "com_high_hotel_01" => Kind::Hotel(HotelKind::GrandHotel),
                    _ => Kind::Building(zone, intensity),
                };
                let sheet = match (zone, intensity) {
                    (Residential, Low) => Sheet::Homes,
                    (Commercial, Low) => Sheet::Shops,
                    (Residential | Commercial, Medium) => Sheet::Midrise,
                    (Industrial, Low | Medium) => Sheet::Workshops,
                    (Industrial, High) => Sheet::Factories,
                    (Residential, High) => Sheet::Towers,
                    (Commercial, High) => Sheet::Offices,
                };
                if style >= styles_of(sheet) {
                    continue;
                }
                let of_zone = at % 9;
                // Two zones or two densities share a sheet.
                let (designs, design) = match sheet {
                    Sheet::Midrise => (6, of_zone % 3 + if zone == Commercial { 3 } else { 0 }),
                    Sheet::Workshops => (6, of_zone),
                    _ => (DESIGNS, of_zone % 3),
                };
                let slot = (style * designs + design) * 4;
                for side in 0..4 {
                    // Only the first is there to choose from.
                    let name = format!("{}_o{side}", styled(name, style));
                    let kind = (side == 0).then_some(kind);
                    add(kind, name, Picture::new(sheet, slot + side));
                }
            }
        }
        for style in 0..styles_of(Sheet::Sites) {
            for (row, (intensity, name)) in INTENSITIES.into_iter().enumerate() {
                for (at, stage) in Stage::ALL.into_iter().enumerate() {
                    let name = format!("construction_{name}_{}", stage.name());
                    let types = INTENSITIES.len() * Stage::ALL.len();
                    let slot = style * types + row * Stage::ALL.len() + at;
                    let kind = Kind::Site(intensity, stage);
                    let picture = Picture::new(Sheet::Sites, slot);
                    add(Some(kind), turnless(&name, style), picture);
                }
            }
        }
        for style in 0..styles_of(Sheet::Public) {
            let civic = CIVIC.map(|(name, it)| (format!("civic_{name}_01"), Kind::Civic(it)));
            let utilities = UTILITIES.map(|(name, it)| (name.to_owned(), Kind::Utility(it)));
            let types = civic.len() + utilities.len();
            for (at, (name, kind)) in civic.into_iter().chain(utilities).enumerate() {
                for side in 0..4 {
                    let name = format!("{}_o{side}", styled(&name, style));
                    let kind = (side == 0).then_some(kind);
                    let slot = (style * types + at) * 4 + side;
                    add(kind, name, Picture::new(Sheet::Public, slot));
                }
            }
        }
        for style in 0..STYLES {
            for (at, (name, kind)) in MARKERS.into_iter().enumerate() {
                // Older drawings of the utilities come before them in each style.
                let before = UTILITIES.len();
                let slot = style * (before + MARKERS.len()) + before + at;
                let picture = Picture::new(Sheet::Utilities, slot);
                add(Some(kind), turnless(name, style), picture);
            }
        }
        let mut slots = 0..;
        let mut plant = |kind, name: &str, style| {
            let slot = slots.next().expect("there is no end");
            let picture = Picture::new(Sheet::Flora, slot);
            add(Some(kind), turnless(name, style), picture);
        };
        for style in 0..STYLES {
            for (name, it) in PLANTS {
                plant(Kind::Plant(it), name, style);
            }
        }
        for style in 0..STYLES {
            for name in FURNITURE {
                plant(Kind::Furniture, &format!("street_{name}_01"), style);
            }
        }
        for style in 0..RECREATION_STYLES {
            for (name, kind) in RECREATION {
                plant(kind, &format!("recreation_{name}_01"), style);
            }
        }
        let mut turning = |name: &str, picture: &dyn Fn(usize) -> Picture| {
            for side in 0..4 {
                add(None, format!("{name}_o{side}"), picture(side));
            }
        };
        for style in 0..STYLES {
            for (at, name) in MODELS.into_iter().enumerate() {
                let name = styled(&format!("vehicle_{name}_01"), style);
                turning(&name, &|side| vehicle_picture(at, style, side));
            }
        }
        for outfit in 0..OUTFITS {
            for (is_cycling, mode) in [(false, "walk"), (true, "cycle")] {
                for pose in 0..POSES {
                    let name = format!("street_{mode}_{outfit}_{pose}");
                    turning(&name, &|side| walker(is_cycling, outfit, pose, side));
                }
            }
        }
        let below = below(&all);
        all.extend(below);
        all
    }

    fn sorted(all: Vec<(Option<Kind>, Entry)>, is_rich: bool) -> Self {
        let mut kinds: Vec<(Kind, Vec<&Entry>)> = Vec::new();
        for (kind, entry) in &all {
            let Some(kind) = *kind else { continue };
            match kinds.iter_mut().find(|(it, _)| *it == kind) {
                Some((_, entries)) => entries.push(entry),
                None => kinds.push((kind, vec![entry])),
            }
        }
        let kinds = kinds.into_iter().map(|(kind, mut entries)| {
            entries.sort_by_cached_key(|entry| id_key(entry.name.trim_end_matches("_o0")));
            (kind, entries.iter().map(|entry| entry.picture).collect())
        });
        Self {
            kinds: kinds.collect(),
            entries: all.into_iter().map(|(_, entry)| entry).collect(),
            is_rich,
            heights: if is_rich { heights() } else { Vec::new() },
        }
    }

    /// How high above the ground something ends that is built, in logical pixels.
    pub fn height(&self, picture: Picture) -> f64 {
        let name = picture.sheet.name();
        let heights = self.heights.iter().find(|(it, _)| *it == name);
        let height = heights.and_then(|(_, heights)| heights.get(picture.slot));
        height.map_or(40.0, |&it| f64::from(it)) * picture.sheet.layout().scale
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn name(&self, picture: Picture) -> &str {
        let entry = self.entries.iter().find(|it| it.picture == picture);
        &entry.expect("all pictures have names").name
    }

    /// Which of the styles a picture has, from 0. Only for pictures with a side in their name.
    pub fn style(&self, picture: Picture) -> usize {
        let name = self.name(picture);
        let name = name.rsplit_once("_o").map_or(name, |(name, _)| name);
        let style = name
            .rsplit_once("_v")
            .and_then(|(_, style)| style.parse().ok());
        style.map_or(0, |style: usize| style - 1)
    }

    /// The pictures of a kind, for `choose`.
    pub fn of(&self, kind: Kind) -> &[Picture] {
        let kinds = self.kinds.iter().find(|(it, _)| *it == kind);
        &kinds.expect("all kinds have pictures").1
    }

    /// Always the same picture for the same name of a thing.
    pub fn pick(&self, kind: Kind, thing: &str) -> Picture {
        choose(self.of(kind), thing)
    }
}

fn heights() -> Vec<(&'static str, Vec<u16>)> {
    let lines = include_str!("heights.txt").lines();
    let lines = lines.filter_map(|line| {
        let mut words = line.split(' ');
        let sheet = words.next()?;
        Some((sheet, words.filter_map(|it| it.parse().ok()).collect()))
    });
    lines.collect()
}

pub fn choose(pictures: &[Picture], thing: &str) -> Picture {
    let share = f64::from(visual_hash(thing)) / 4_294_967_296.0;
    pictures[(share * pictures.len() as f64) as usize]
}

/// The FNV-1a hash of the UTF-16 code units.
pub fn stable_hash(text: &str) -> u32 {
    let units = text.encode_utf16();
    units.fold(0x811c_9dc5, |hash, unit| {
        (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193)
    })
}

/// Mixes the bits further, so that similar names differ.
pub fn visual_hash(text: &str) -> u32 {
    let hash = stable_hash(text);
    let hash = (hash ^ (hash >> 16)).wrapping_mul(0x85eb_ca6b);
    let hash = (hash ^ (hash >> 13)).wrapping_mul(0xc2b2_ae35);
    hash ^ (hash >> 16)
}

/// How many pixels high a sheet is.
pub fn sheet_height(catalog: &Catalog, sheet: Sheet) -> usize {
    let on_sheet = catalog.entries.iter().map(|it| it.picture);
    let on_sheet = on_sheet.filter(|it| it.sheet == sheet);
    let last = on_sheet.map(|it| it.slot).max();
    let layout = sheet.layout();
    last.map_or(0, |last| last / layout.columns + 1) * layout.height
}
