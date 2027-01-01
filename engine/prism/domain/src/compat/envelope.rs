use crate::cadastre::graph::CadastralGraph;
use crate::cadastre::types::CadastralSnapshot;
use crate::error::P2AError;
use crate::world::import::WorldMirror;
use crate::world::types::WorldFoundationSnapshot;

/// The ground and the parcels of a save, both checked.
#[derive(Clone, Debug, PartialEq)]
pub struct P2AMirror {
    pub world: WorldMirror,
    pub cadastre: CadastralGraph,
}

impl P2AMirror {
    pub fn new(
        world: WorldFoundationSnapshot,
        cadastre: CadastralSnapshot,
    ) -> Result<Self, P2AError> {
        Ok(Self {
            world: world.try_into()?,
            cadastre: CadastralGraph::try_from_snapshot(cadastre)?,
        })
    }
}

pub(super) fn decode_error(error: serde_json::Error) -> P2AError {
    P2AError::Decode {
        message: error.to_string(),
    }
}
