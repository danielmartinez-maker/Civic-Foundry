use serde::{Deserialize, Serialize};

use super::graph::CadastralGraph;
use super::mutation::CadastralMutationResult;
use super::types::{EasementKind, WorldPoint};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum CadastralCommand {
    Split {
        parcel_id: String,
        cut_line: Vec<WorldPoint>,
    },
    Assemble {
        parcel_ids: Vec<String>,
    },
    CreateEasement {
        parcel_ids: Vec<String>,
        easement_kind: EasementKind,
        geometry: Vec<WorldPoint>,
    },
    RemoveEasement {
        easement_id: String,
    },
    RightOfWay {
        parcel_id: String,
        geometry: Vec<WorldPoint>,
    },
}

impl CadastralCommand {
    #[must_use]
    pub fn apply(&self, graph: &mut CadastralGraph) -> CadastralMutationResult {
        match self {
            Self::Split {
                parcel_id,
                cut_line,
            } => graph.split_parcel(parcel_id, cut_line),
            Self::Assemble { parcel_ids } => graph.assemble_parcels(parcel_ids),
            Self::CreateEasement {
                parcel_ids,
                easement_kind,
                geometry,
            } => graph.create_easement(parcel_ids, *easement_kind, geometry),
            Self::RemoveEasement { easement_id } => graph.remove_easement(easement_id),
            Self::RightOfWay {
                parcel_id,
                geometry,
            } => graph.dedicate_right_of_way(parcel_id, geometry),
        }
    }
}
