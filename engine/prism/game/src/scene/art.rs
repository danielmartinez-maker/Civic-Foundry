//! The pictures of the city and where they are on the sheets, from
//! `PassAAssetManifest.ts` and `VariantSelector.ts`.

use prism_city::building_types::Intensity;
use prism_city::roads::RoadKind;
use prism_city::services::ServiceKind;
use prism_city::signals::Control;
use prism_city::utilities::UtilityKind;
use prism_city::zones::ZoneKind;
use prism_domain::cadastre::id_order::id_key;
use prism_domain::transit::DepotKind;
use prism_domain::world::types::Biome;

/// How large pictures are shown without zoom.
pub const SCALE: f64 = 0.5;

/// Everything is drawn in this many styles.
pub const STYLES: usize = 10;

/// A sheet of pictures of the same size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheet {
    Terrain,
    Roads,
    Buildings,
    Construction,
    Civic,
    Utilities,
    Vegetation,
    Vehicles,
}

/// How pictures lie on a sheet, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub columns: usize,
    pub width: usize,
    pub height: usize,
    /// The point of a picture that goes on the middle of its cell.
    pub anchor: (usize, usize),
}

const fn layout(columns: usize, size: (usize, usize), anchor: (usize, usize)) -> Layout {
    Layout {
        columns,
        width: size.0,
        height: size.1,
        anchor,
    }
}

impl Sheet {
    pub const ALL: [Self; 8] = [
        Self::Terrain,
        Self::Roads,
        Self::Buildings,
        Self::Construction,
        Self::Civic,
        Self::Utilities,
        Self::Vegetation,
        Self::Vehicles,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Terrain => "terrain",
            Self::Roads => "roads",
            Self::Buildings => "buildings",
            Self::Construction => "construction",
            Self::Civic => "civic",
            Self::Utilities => "utilities",
            Self::Vegetation => "vegetation",
            Self::Vehicles => "vehicles",
        }
    }

    pub fn layout(self) -> Layout {
        const FLAT: (usize, usize) = (128, 64);
        const TALL: (usize, usize) = (128, 192);
        match self {
            Self::Terrain => layout(8, FLAT, (64, 32)),
            Self::Roads => layout(16, FLAT, (64, 32)),
            Self::Buildings => layout(32, TALL, (64, 160)),
            Self::Construction | Self::Civic => layout(16, TALL, (64, 160)),
            Self::Utilities => layout(8, TALL, (64, 160)),
            Self::Vegetation => layout(10, (96, 160), (48, 144)),
            Self::Vehicles => layout(48, (80, 64), (40, 43)),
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
    const ALL: [Self; 4] = [Self::Site, Self::Foundation, Self::Structure, Self::Facade];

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
    Recreation,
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
}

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

const UTILITIES: [(&str, Kind); 7] = [
    ("utility_power_01", Kind::Utility(UtilityKind::Power)),
    ("utility_water_01", Kind::Utility(UtilityKind::Water)),
    ("utility_landfill_01", Kind::Utility(UtilityKind::Landfill)),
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

const RECREATION: [&str; 8] = [
    "playground",
    "picnic",
    "court",
    "fitness",
    "bike-parking",
    "trailhead",
    "pocket-park",
    "dog-run",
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
    Picture::new(Sheet::Roads, (style * 4 + kind) * 16 + sides as usize)
}

/// A vehicle seen from one of four sides.
pub fn vehicle(model: Model, style: usize, side: usize) -> Picture {
    let family = style * MODELS.len() + model as usize;
    Picture::new(Sheet::Vehicles, family * 4 + side)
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
}

impl Default for Catalog {
    fn default() -> Self {
        Self::new()
    }
}

impl Catalog {
    pub fn new() -> Self {
        let mut all: Vec<(Option<Kind>, Entry)> = Vec::new();
        let mut add = |kind: Option<Kind>, name: String, sheet: Sheet, slot: usize| {
            let picture = Picture::new(sheet, slot);
            all.push((kind, Entry { name, picture }));
        };
        for style in 0..STYLES {
            for (at, (biome, name)) in GROUND.into_iter().enumerate() {
                for twin in 0..2 {
                    let name = format!("terrain_{name}_{:02}", style * 2 + twin + 1);
                    let slot = (style * GROUND.len() + at) * 2 + twin;
                    add(Some(Kind::Ground(biome)), name, Sheet::Terrain, slot);
                }
            }
        }
        for style in 0..STYLES {
            for (at, kind) in ROAD_TYPES.into_iter().enumerate() {
                for mask in 0..16 {
                    let name = styled(&format!("road_{kind}_mask_{mask:02}"), style);
                    let slot = (style * ROAD_TYPES.len() + at) * 16 + mask;
                    add(None, name, Sheet::Roads, slot);
                }
            }
        }
        let turnless = |name: &str, style| styled(name, style) + "_o0";
        for style in 0..STYLES {
            for (at, (name, zone, intensity)) in BUILDINGS.into_iter().enumerate() {
                let kind = Kind::Building(zone, intensity);
                let slot = style * BUILDINGS.len() + at;
                add(Some(kind), turnless(name, style), Sheet::Buildings, slot);
            }
        }
        for style in 0..STYLES {
            for (row, (intensity, name)) in INTENSITIES.into_iter().enumerate() {
                for (at, stage) in Stage::ALL.into_iter().enumerate() {
                    let name = format!("construction_{name}_{}", stage.name());
                    let types = INTENSITIES.len() * Stage::ALL.len();
                    let slot = style * types + row * Stage::ALL.len() + at;
                    let kind = Kind::Site(intensity, stage);
                    add(
                        Some(kind),
                        turnless(&name, style),
                        Sheet::Construction,
                        slot,
                    );
                }
            }
        }
        for style in 0..STYLES {
            for (at, (name, civic)) in CIVIC.into_iter().enumerate() {
                let name = turnless(&format!("civic_{name}_01"), style);
                let slot = style * CIVIC.len() + at;
                add(Some(Kind::Civic(civic)), name, Sheet::Civic, slot);
            }
        }
        for style in 0..STYLES {
            for (at, (name, kind)) in UTILITIES.into_iter().enumerate() {
                let slot = style * UTILITIES.len() + at;
                add(Some(kind), turnless(name, style), Sheet::Utilities, slot);
            }
        }
        let mut slots = 0..;
        let mut plant = |kind, name: &str, style| {
            let slot = slots.next().expect("there is no end");
            add(Some(kind), turnless(name, style), Sheet::Vegetation, slot);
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
            for name in RECREATION {
                plant(Kind::Recreation, &format!("recreation_{name}_01"), style);
            }
        }
        let mut slots = 0..;
        let mut turning = |name: &str| {
            for side in 0..4 {
                let slot = slots.next().expect("there is no end");
                add(None, format!("{name}_o{side}"), Sheet::Vehicles, slot);
            }
        };
        for style in 0..STYLES {
            for name in MODELS {
                turning(&styled(&format!("vehicle_{name}_01"), style));
            }
        }
        for outfit in 0..OUTFITS {
            for mode in ["walk", "cycle"] {
                for pose in 0..POSES {
                    turning(&format!("street_{mode}_{outfit}_{pose}"));
                }
            }
        }
        Self::sorted(all)
    }

    fn sorted(all: Vec<(Option<Kind>, Entry)>) -> Self {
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
        }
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
    let count = on_sheet.count();
    let layout = sheet.layout();
    count.div_ceil(layout.columns) * layout.height
}
