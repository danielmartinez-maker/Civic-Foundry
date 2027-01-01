#![allow(clippy::unwrap_used, reason = "a test stops where something is missing")]

use prism_domain::cadastre::commands::CadastralCommand;
use prism_domain::cadastre::types::WorldPoint;
use prism_domain::canonical::hash::prism_canonical_hash_v1;
use prism_domain::chrono::{ChronoError, ChronoHistory, ChronoJournal, ChronoSequence, replay};
use prism_domain::compat::city_save::{ImportedLand, SaveMarker};
use prism_domain::compat::envelope::import_envelope_json;
use serde_json::{Value, json};

fn land() -> ImportedLand {
    let vectors: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/prism-p2a/hash-vectors.json"
    ))
    .unwrap();
    let envelope = vectors["vectors"][0]["envelope"].to_string();
    ImportedLand {
        marker: SaveMarker::SaveVersion(15),
        tick: 42,
        mirror: import_envelope_json(envelope.as_bytes()).unwrap(),
        earthworks: None,
    }
}

fn sequence(tick: u64, phase: u16, ordinal: u32) -> ChronoSequence {
    ChronoSequence {
        tick,
        phase,
        ordinal,
    }
}

fn split() -> CadastralCommand {
    CadastralCommand::Split {
        parcel_id: "p0".into(),
        cut_line: vec![
            WorldPoint { x: 10.0, y: 0.0 },
            WorldPoint { x: 10.0, y: 20.0 },
        ],
    }
}

fn history_with_split() -> ChronoHistory {
    let mut journal = ChronoJournal::new(land());
    assert!(journal.apply(sequence(42, 1, 0), split()).is_ok());
    journal.into_history()
}

#[test]
fn serialized_history_replays_and_can_continue_at_the_same_tick() {
    let mut live = ChronoJournal::new(land());
    let split_at = sequence(42, 1, 0);
    live.apply(split_at, split()).unwrap();
    let mut restored = replay(live.history().clone()).unwrap();
    let serialized = serde_json::to_vec(live.history()).unwrap();
    let persisted = serde_json::from_slice::<ChronoHistory>(&serialized).unwrap();
    assert_eq!(replay(persisted).unwrap().land(), restored.land());
    assert_eq!(restored.land(), live.land());

    let assemble = CadastralCommand::Assemble {
        parcel_ids: live
            .land()
            .mirror
            .cadastre
            .list_parcels()
            .iter()
            .map(|p| p.id.clone())
            .collect(),
    };
    let assemble_at = sequence(42, 1, 1);
    live.apply(assemble_at, assemble.clone()).unwrap();
    restored.apply(assemble_at, assemble).unwrap();
    assert_eq!(restored.into_history(), live.history().clone());
    assert_eq!(live.land().mirror.cadastre.list_parcels().len(), 1);
    assert_eq!(live.land().tick, 42);
}

#[test]
fn invalid_or_out_of_order_edits_leave_the_journal_and_city_unchanged() {
    let mut journal = ChronoJournal::new(land());
    let before = prism_canonical_hash_v1(&journal.land().mirror);
    assert!(matches!(
        journal.apply(sequence(41, 0, 0), split()),
        Err(ChronoError::OutOfOrder { .. })
    ));
    let bad = CadastralCommand::Split {
        parcel_id: "missing".into(),
        cut_line: Vec::new(),
    };
    let at = sequence(42, 1, 0);
    assert!(matches!(
        journal.apply(at, bad),
        Err(ChronoError::Rejected { .. })
    ));
    assert!(journal.history().events.is_empty());
    assert_eq!(prism_canonical_hash_v1(&journal.land().mirror), before);
    journal.apply(at, split()).unwrap();
    let after = journal.history().clone();
    assert!(matches!(
        journal.apply(at, split()),
        Err(ChronoError::OutOfOrder { .. })
    ));
    assert_eq!(journal.history(), &after);
}

#[test]
fn replay_rejects_changed_checkpoints_events_or_sequence_order() {
    let history = history_with_split();
    let mut checkpoint = serde_json::to_value(&history).unwrap();
    checkpoint["checkpoint"]["world"]["seed"] = json!(123);
    assert!(matches!(
        replay(serde_json::from_value(checkpoint).unwrap()),
        Err(ChronoError::CheckpointHashMismatch { .. })
    ));

    let mut event = serde_json::to_value(&history).unwrap();
    event["events"][0]["cadastreHash"] = json!("falsified");
    assert!(matches!(
        replay(serde_json::from_value(event).unwrap()),
        Err(ChronoError::EventHashMismatch { .. })
    ));

    let mut unordered = history;
    unordered.events[0].sequence.tick = 41;
    assert!(matches!(
        replay(unordered),
        Err(ChronoError::OutOfOrder { .. })
    ));
}
