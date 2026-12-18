//! Imports the land and geography projection of Civic Foundry saves.

use serde::Deserialize;

use crate::cadastre::types::CadastralSnapshot;
use crate::canonical::hash::JS_MAX_SAFE_INTEGER_U64;
use crate::compat::envelope::{DecodedP2AEnvelope, P2AMirror, decode_error};
use crate::error::P2AError;
use crate::world::types::WorldFoundationSnapshot;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SaveHeader {
    save_version: u32,
    game_version: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CitySaveProjection {
    clock: SaveClock,
    world: WorldFoundationSnapshot,
    urban_fabric: CadastralSnapshot,
}

#[derive(Debug, Deserialize)]
struct SaveClock {
    tick: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportedCity {
    pub save_version: u32,
    pub tick: u64,
    pub mirror: P2AMirror,
}

/// Read world and cadastre directly from the supported city-save formats.
/// The remaining domains continue to hydrate through the game's save reader.
pub fn import_city_save_json(bytes: &[u8]) -> Result<ImportedCity, P2AError> {
    let header: SaveHeader = serde_json::from_slice(bytes).map_err(decode_error)?;
    if !matches!(
        (header.save_version, header.game_version.as_str()),
        (9, "0.9.0-urban-fabric")
            | (10, "0.10.0-transportation-3r")
            | (11, "0.11.0-civic-institutions")
            | (12, "0.12.0-mobility-transit")
            | (13, "0.13.0-economy")
            | (14, "0.14.0-real-estate")
            | (15, "0.15.0-property-markets")
    ) {
        return Err(P2AError::UnsupportedSourceVersion {
            save_version: header.save_version,
            game_version: header.game_version,
        });
    }

    let save: CitySaveProjection = serde_json::from_slice(bytes).map_err(decode_error)?;
    if save.clock.tick > JS_MAX_SAFE_INTEGER_U64 {
        return Err(P2AError::Decode {
            message: "clock.tick must be a safe integer".into(),
        });
    }
    let mirror = DecodedP2AEnvelope {
        world: save.world,
        cadastre: save.urban_fabric,
    }
    .try_into()?;
    Ok(ImportedCity {
        save_version: header.save_version,
        tick: save.clock.tick,
        mirror,
    })
}
