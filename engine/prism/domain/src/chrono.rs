//! Versioned spatial checkpoints and deterministic replay of committed cadastral edits.

use serde::{Deserialize, Serialize};

use crate::cadastre::commands::CadastralCommand;
use crate::cadastre::types::CadastralSnapshot;
use crate::canonical::hash::{prism_cadastral_hash_v1, prism_canonical_hash_v1};
use crate::compat::city_save::{ImportedLand, SaveMarker, SavedEarthworks};
use crate::compat::envelope::DecodedP2AEnvelope;
use crate::error::P2AError;
use crate::world::types::WorldFoundationSnapshot;

const CHRONO_FORMAT_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ChronoSequence {
    pub tick: u64,
    pub phase: u16,
    pub ordinal: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChronoCheckpoint {
    #[serde(flatten)]
    marker: SaveMarker,
    tick: u64,
    canonical_hash: String,
    world: WorldFoundationSnapshot,
    cadastre: CadastralSnapshot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    earthworks: Option<SavedEarthworks>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChronoEvent {
    pub sequence: ChronoSequence,
    pub command: CadastralCommand,
    pub cadastre_hash: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChronoHistory {
    pub format_version: u32,
    pub checkpoint: ChronoCheckpoint,
    pub events: Vec<ChronoEvent>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChronoError {
    UnsupportedFormat(u32),
    InvalidCheckpoint(P2AError),
    CheckpointHashMismatch {
        expected: String,
        actual: String,
    },
    OutOfOrder {
        sequence: ChronoSequence,
        previous: Option<ChronoSequence>,
    },
    Rejected {
        sequence: ChronoSequence,
        reasons: Vec<String>,
    },
    EventHashMismatch {
        sequence: ChronoSequence,
        expected: String,
        actual: String,
    },
}

pub struct ChronoJournal {
    land: ImportedLand,
    history: ChronoHistory,
}

impl ChronoJournal {
    #[must_use]
    pub fn new(land: ImportedLand) -> Self {
        let checkpoint = ChronoCheckpoint {
            marker: land.marker,
            tick: land.tick,
            canonical_hash: prism_canonical_hash_v1(&land.mirror),
            world: land.mirror.world.snapshot().clone(),
            cadastre: land.mirror.cadastre.snapshot(),
            earthworks: land.earthworks.clone(),
        };
        Self {
            land,
            history: ChronoHistory {
                format_version: CHRONO_FORMAT_VERSION,
                checkpoint,
                events: Vec::new(),
            },
        }
    }

    #[must_use]
    pub fn land(&self) -> &ImportedLand {
        &self.land
    }

    #[must_use]
    pub fn history(&self) -> &ChronoHistory {
        &self.history
    }

    #[must_use]
    pub fn into_history(self) -> ChronoHistory {
        self.history
    }

    pub fn apply(
        &mut self,
        sequence: ChronoSequence,
        command: CadastralCommand,
    ) -> Result<(), ChronoError> {
        let previous = self.history.events.last().map(|event| event.sequence);
        if sequence.tick < self.land.tick || previous.is_some_and(|last| sequence <= last) {
            return Err(ChronoError::OutOfOrder { sequence, previous });
        }
        let result = command.apply(&mut self.land.mirror.cadastre);
        if !result.committed {
            return Err(ChronoError::Rejected {
                sequence,
                reasons: result.rejection_reasons,
            });
        }
        self.land.tick = sequence.tick;
        self.history.events.push(ChronoEvent {
            sequence,
            command,
            cadastre_hash: prism_cadastral_hash_v1(&self.land.mirror.cadastre),
        });
        Ok(())
    }
}

/// Restore the spatial checkpoint and verify each committed edit before
/// returning a journal that can continue from the same logical sequence.
pub fn replay(history: ChronoHistory) -> Result<ChronoJournal, ChronoError> {
    if history.format_version != CHRONO_FORMAT_VERSION {
        return Err(ChronoError::UnsupportedFormat(history.format_version));
    }

    let checkpoint = history.checkpoint;
    let mirror = DecodedP2AEnvelope {
        world: checkpoint.world,
        cadastre: checkpoint.cadastre,
    }
    .try_into()
    .map_err(ChronoError::InvalidCheckpoint)?;

    let actual = prism_canonical_hash_v1(&mirror);
    if actual != checkpoint.canonical_hash {
        return Err(ChronoError::CheckpointHashMismatch {
            expected: checkpoint.canonical_hash,
            actual,
        });
    }

    let mut journal = ChronoJournal::new(ImportedLand {
        marker: checkpoint.marker,
        tick: checkpoint.tick,
        mirror,
        earthworks: checkpoint.earthworks,
    });
    journal.history.events.reserve(history.events.len());
    for event in history.events {
        journal.apply(event.sequence, event.command)?;
        let applied = journal
            .history
            .events
            .last()
            .expect("successful apply records the edit");
        if applied.cadastre_hash != event.cadastre_hash {
            return Err(ChronoError::EventHashMismatch {
                sequence: event.sequence,
                expected: event.cadastre_hash,
                actual: applied.cadastre_hash.clone(),
            });
        }
    }
    Ok(journal)
}
