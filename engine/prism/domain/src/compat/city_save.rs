//! Imports the land and geography projection of Civic Foundry saves.

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::buildings::{Building, SavedLotBuilding};
use crate::cadastre::types::CadastralSnapshot;
use crate::canonical::hash::JS_MAX_SAFE_INTEGER_U64;
use crate::compat::envelope::{DecodedP2AEnvelope, P2AMirror, decode_error};
use crate::error::P2AError;
use crate::js_math::MAX_SAFE_INTEGER;
use crate::world::types::WorldFoundationSnapshot;

/// Game version that each numbered save must carry, starting at V9.
const NUMBERED_GAME_VERSIONS: [&str; 26] = [
    "0.9.0-urban-fabric",
    "0.10.0-transportation-3r",
    "0.11.0-civic-institutions",
    "0.12.0-mobility-transit",
    "0.13.0-economy",
    "0.14.0-real-estate",
    "0.15.0-property-markets",
    "0.16.0-mortgages",
    "0.17.0-development-finance",
    "0.18.0-planning",
    "0.19.0-redevelopment",
    "0.20.0-households",
    "0.21.0-life-cycle",
    "0.22.0-construction-ledger",
    "0.23.0-crash-responders",
    "0.24.0-signal-timing",
    "0.25.0-curb-regulation",
    "0.26.0-water-supply",
    "0.27.0-wastewater",
    "0.28.0-pavement-maintenance",
    "0.29.0-civic-employment",
    "0.30.0-crossing-priority",
    "0.31.0-terrain-sculpting",
    "0.32.0-turn-restrictions",
    "0.33.0-unemployment-duration",
    "0.34.0-alternate-feeder-isolation",
];
const OLDEST_NUMBERED_VERSION: usize = 9;
/// Matches `SAVE_FORMAT` in `src/save/save.ts`.
const SAVE_FORMAT: u32 = 1;
/// First numbered version that saves `transitFleet`.
const FIRST_WITH_FLEET: u32 = 12;
/// First numbered version that saves `terrainSculpting`.
const FIRST_WITH_EARTHWORKS: u32 = 31;
/// First numbered version that saves `privateCarLeftTurnBans`.
const FIRST_WITH_TURN_BANS: u32 = 32;

/// How a save says which format it uses. Cities saved before format 1 carry a
/// V number instead.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SaveMarker {
    SaveVersion(u32),
    SaveFormat(u32),
}

impl SaveMarker {
    /// Whether this is a numbered save older than a version.
    fn is_before(self, version: u32) -> bool {
        matches!(self, Self::SaveVersion(own) if own < version)
    }
}

/// Keeps "absent" apart from `null`, which is an invalid marker.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveHeader {
    #[serde(default, deserialize_with = "present")]
    save_format: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    save_version: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    game_version: Option<Value>,
}

fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CitySaveProjection {
    clock: SaveClock,
    world: WorldFoundationSnapshot,
    urban_fabric: CadastralSnapshot,
    #[serde(default)]
    terrain_sculpting: Option<SavedEarthworks>,
    treasury: SavedTreasury,
    roads: SavedRoads,
    #[serde(default)]
    private_car_left_turn_bans: Option<Vec<String>>,
    zoning: Cells<SavedZonedCell>,
    buildings: Items<SavedLotBuilding>,
    utilities: Facilities,
    services: Facilities,
    transit: SavedTransit,
    #[serde(default)]
    transit_fleet: Option<SavedFleet>,
    #[serde(rename = "zoningV2")]
    zoning_v2: ParcelZoning,
    #[serde(rename = "buildingsV2")]
    buildings_v2: Vec<Building>,
    property_market: PropertyMarket,
}

#[derive(Debug, Deserialize)]
struct Cells<T> {
    cells: Vec<T>,
}

#[derive(Debug, Deserialize)]
struct Items<T> {
    items: Vec<T>,
}

#[derive(Debug, Deserialize)]
struct Facilities {
    facilities: Vec<Place>,
}

#[derive(Debug, Deserialize)]
struct SavedTransit {
    network: SavedStops,
}

#[derive(Debug, Deserialize)]
struct SavedStops {
    stops: Vec<Place>,
}

#[derive(Debug, Deserialize)]
struct SavedFleet {
    depots: Vec<Place>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParcelZoning {
    parcel_assignments: Vec<ParcelReference>,
}

#[derive(Debug, Deserialize)]
struct PropertyMarket {
    holdings: Vec<SavedHolding>,
    transactions: Vec<PropertyDeal>,
}

/// A parcel in the property market and who owns it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedHolding {
    pub parcel_id: String,
    pub owner_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ParcelReference {
    parcel_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PropertyDeal {
    parcel_ids: Vec<String>,
}

/// Coordinates are not checked against the map here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Place {
    pub x: f64,
    pub y: f64,
}

/// Coordinates are not checked against the map here.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct SavedZonedCell {
    pub x: f64,
    pub y: f64,
    pub zone: SavedZoneKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SavedZoneKind {
    Residential,
    Commercial,
    Industrial,
}

/// What must not be built over or change its parcel, besides buildings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedOccupancy {
    /// Also transit stops and depots.
    pub facilities: Vec<Place>,
    /// Parcels with zoning rules of their own.
    pub ruled_parcels: BTreeSet<String>,
    pub holdings: Vec<SavedHolding>,
    /// Parcels that were ever sold.
    pub traded_parcels: BTreeSet<String>,
}

/// Loading checks that the balance is not negative.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct SavedTreasury {
    pub balance: f64,
    /// Oldest first.
    pub transactions: Vec<SavedPosting>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedPosting {
    pub amount: f64,
    pub reason: String,
    pub balance_after: f64,
}

/// Coordinates are not checked against the map here.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct SavedRoads {
    #[serde(deserialize_with = "road_revision")]
    pub revision: u64,
    pub cells: Vec<SavedRoad>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct SavedRoad {
    pub x: f64,
    pub y: f64,
    #[serde(rename = "type")]
    pub kind: SavedRoadKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum SavedRoadKind {
    Local,
    Collector,
    Arterial,
}

/// The game rounds down and does not go below zero.
fn road_revision<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    let revision = f64::deserialize(deserializer)?.floor().max(0.0);
    if revision > MAX_SAFE_INTEGER {
        return Err(serde::de::Error::custom("roads.revision is too large"));
    }
    Ok(revision as u64)
}

/// What reshaping the ground needs beyond the ground itself.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedEarthworks {
    /// Number of edits so far.
    pub revision: u64,
    /// Where building is allowed once the ground is dry and level enough.
    pub buildable_permissions: Vec<bool>,
}

#[derive(Debug, Deserialize)]
struct SaveClock {
    tick: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedCity {
    pub land: ImportedLand,
    pub treasury: SavedTreasury,
    pub roads: SavedRoads,
    /// Names of turns, not checked against the roads here.
    pub private_car_left_turn_bans: Vec<String>,
    pub zones: Vec<SavedZonedCell>,
    pub lot_buildings: Vec<SavedLotBuilding>,
    pub buildings: Vec<Building>,
    pub occupancy: SavedOccupancy,
}

/// The ground and who owns it.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedLand {
    pub marker: SaveMarker,
    pub tick: u64,
    pub mirror: P2AMirror,
    /// Absent from saves older than V31, which were never reshaped.
    pub earthworks: Option<SavedEarthworks>,
}

/// Read world, cadastre, money and roads directly from the supported city-save formats.
/// The remaining domains continue to hydrate through the game's save reader.
pub fn import_city_save_json(bytes: &[u8]) -> Result<ImportedCity, P2AError> {
    let header: SaveHeader = serde_json::from_slice(bytes).map_err(decode_error)?;
    let marker = read_marker(header)?;

    let save: CitySaveProjection = serde_json::from_slice(bytes).map_err(decode_error)?;
    if save.clock.tick > JS_MAX_SAFE_INTEGER_U64 {
        return Err(P2AError::Decode {
            message: "clock.tick must be a safe integer".into(),
        });
    }
    if save.treasury.balance < 0.0 {
        return Err(P2AError::Decode {
            message: "treasury.balance must not be negative".into(),
        });
    }
    let mirror = DecodedP2AEnvelope {
        world: save.world,
        cadastre: save.urban_fabric,
    }
    .try_into()?;
    let earthworks = read_earthworks(marker, save.terrain_sculpting, &mirror)?;
    let private_car_left_turn_bans = match save.private_car_left_turn_bans {
        _ if marker.is_before(FIRST_WITH_TURN_BANS) => Vec::new(),
        Some(bans) => bans,
        None => {
            return Err(P2AError::Decode {
                message: "missing privateCarLeftTurnBans".into(),
            });
        }
    };
    let depots = match save.transit_fleet {
        _ if marker.is_before(FIRST_WITH_FLEET) => Vec::new(),
        Some(fleet) => fleet.depots,
        None => {
            return Err(P2AError::Decode {
                message: "missing transitFleet".into(),
            });
        }
    };
    let ruled = save.zoning_v2.parcel_assignments.into_iter();
    let deals = save.property_market.transactions.into_iter();
    let occupancy = SavedOccupancy {
        facilities: [
            save.utilities.facilities,
            save.services.facilities,
            save.transit.network.stops,
            depots,
        ]
        .concat(),
        ruled_parcels: ruled.map(|assignment| assignment.parcel_id).collect(),
        holdings: save.property_market.holdings,
        traded_parcels: deals.flat_map(|deal| deal.parcel_ids).collect(),
    };
    Ok(ImportedCity {
        land: ImportedLand {
            marker,
            tick: save.clock.tick,
            mirror,
            earthworks,
        },
        treasury: save.treasury,
        roads: save.roads,
        private_car_left_turn_bans,
        zones: save.zoning.cells,
        lot_buildings: save.buildings.items,
        buildings: save.buildings_v2,
        occupancy,
    })
}

/// Applies the same rules as `hydrateCoreV31` and `restoreTerrainSculpting`.
fn read_earthworks(
    marker: SaveMarker,
    saved: Option<SavedEarthworks>,
    mirror: &P2AMirror,
) -> Result<Option<SavedEarthworks>, P2AError> {
    if marker.is_before(FIRST_WITH_EARTHWORKS) {
        return Ok(None);
    }
    let samples = &mirror.world.snapshot().terrain.samples;
    let valid = saved.filter(|saved| {
        saved.revision <= JS_MAX_SAFE_INTEGER_U64
            && saved.buildable_permissions.len() == samples.len()
            && saved
                .buildable_permissions
                .iter()
                .zip(samples)
                .all(|(&permitted, sample)| {
                    !sample.can_be_built_on() || permitted == sample.buildable
                })
    });
    valid.map(Some).ok_or_else(|| P2AError::Decode {
        message: "missing or invalid terrainSculpting".into(),
    })
}

/// Applies the same rules as `hydrateCore` in `src/save/save.ts`.
fn read_marker(header: SaveHeader) -> Result<SaveMarker, P2AError> {
    let Some(format) = header.save_format else {
        return read_numbered_marker(header.save_version, header.game_version);
    };
    if header.save_version.is_some() || header.game_version.is_some() {
        return Err(P2AError::InvalidSaveMarkers {
            message: "both old and new save markers".into(),
        });
    }
    match format.as_u64() {
        Some(found) if found == u64::from(SAVE_FORMAT) => Ok(SaveMarker::SaveFormat(SAVE_FORMAT)),
        Some(found @ 1..=JS_MAX_SAFE_INTEGER_U64) => Err(P2AError::UnsupportedSaveFormat { found }),
        _ => Err(P2AError::InvalidSaveMarkers {
            message: format!("saveFormat {format} is not a positive integer"),
        }),
    }
}

fn read_numbered_marker(
    save_version: Option<Value>,
    game_version: Option<Value>,
) -> Result<SaveMarker, P2AError> {
    let missing = |field: &str| P2AError::Decode {
        message: format!("missing or invalid {field}"),
    };
    let version = save_version
        .and_then(|value| u32::try_from(value.as_u64()?).ok())
        .ok_or_else(|| missing("saveVersion"))?;
    let game_version = match game_version {
        Some(Value::String(game_version)) => game_version,
        _ => return Err(missing("gameVersion")),
    };
    let expected = (version as usize)
        .checked_sub(OLDEST_NUMBERED_VERSION)
        .and_then(|index| NUMBERED_GAME_VERSIONS.get(index));
    if expected == Some(&game_version.as_str()) {
        Ok(SaveMarker::SaveVersion(version))
    } else {
        Err(P2AError::UnsupportedSourceVersion {
            save_version: version,
            game_version,
        })
    }
}
