use std::collections::HashSet;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use prism_domain::cadastre::commands::CadastralCommand;
use prism_domain::cadastre::generation::{Coord, ZonedCell, generate_parcels};
use prism_domain::cadastre::geometry::{PolygonOperation, combine_polygons};
use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::cadastre::types::{CadastralSnapshot, PolygonRing};
use prism_domain::canonical::hash::prism_canonical_hash_v1;
use prism_domain::chrono::{ChronoHistory, ChronoJournal, ChronoSequence, replay};
use prism_domain::compat::city_save::{ImportedLand, SaveMarker, import_city_save_json};
use prism_domain::error::P2AError;
use prism_domain::routing::route_batch;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct EditBatch {
    cadastre: CadastralSnapshot,
    commands: Vec<CadastralCommand>,
}

#[derive(Deserialize)]
struct TownPlan {
    zones: Vec<ZonedCell>,
    roads: HashSet<Coord>,
    unbuildable: HashSet<Coord>,
}

#[derive(Deserialize)]
struct PolygonCase {
    operation: PolygonOperation,
    subject: Vec<PolygonRing>,
    clip: Vec<PolygonRing>,
}

#[derive(Deserialize)]
struct PendingEdit {
    sequence: ChronoSequence,
    command: CadastralCommand,
}

fn main() -> ExitCode {
    match run() {
        Ok(output) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<Value, String> {
    const USAGE: &str = "usage: prism-city-inspect <save.json|->\n       prism-city-inspect --checkpoint <save.json|->\n       prism-city-inspect --replay <history.json|->\n       prism-city-inspect --append <history.json> <edits.json|->\n       prism-city-inspect --edit-batch <edits.json|->\n       prism-city-inspect --parcel-batch <plans.json|->\n       prism-city-inspect --polygon-batch <polygons.json|->\n       prism-city-inspect --route-batch <routes.json|->";
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [source] => Ok(summarize(&read_land(source)?)),
        [flag, source] if flag == "--checkpoint" => {
            write_history(ChronoJournal::new(read_land(source)?))
        }
        [flag, source] if flag == "--replay" => Ok(summarize(read_history(source)?.land())),
        [flag, history, edits] if flag == "--append" && history != "-" => {
            let mut journal = read_history(history)?;
            let edits: Vec<PendingEdit> = serde_json::from_slice(&read_input(edits)?)
                .map_err(|error| format!("invalid ordered edits: {error}"))?;
            for edit in edits {
                journal
                    .apply(edit.sequence, edit.command)
                    .map_err(|error| format!("Chrono could not apply edit: {error:?}"))?;
            }
            write_history(journal)
        }
        [flag, source] if flag == "--edit-batch" => edit_batch(&read_input(source)?),
        [flag, source] if flag == "--parcel-batch" => parcel_batch(&read_input(source)?),
        [flag, source] if flag == "--polygon-batch" => polygon_batch(&read_input(source)?),
        [flag, source] if flag == "--route-batch" => {
            let request = serde_json::from_slice(&read_input(source)?)
                .map_err(|error| format!("invalid routing batch: {error}"))?;
            let routes = route_batch(request)
                .map_err(|error| format!("Prism could not route the batch: {error:?}"))?;
            serde_json::to_value(routes)
                .map_err(|error| format!("failed to serialize routes: {error}"))
        }
        _ => Err(USAGE.into()),
    }
}

/// Applies each command in turn and reports its result with the parcels after it.
fn edit_batch(bytes: &[u8]) -> Result<Value, String> {
    let batch: EditBatch =
        serde_json::from_slice(bytes).map_err(|error| format!("invalid edit batch: {error}"))?;
    let mut graph = CadastralGraph::try_from_snapshot(batch.cadastre)
        .map_err(|error| format!("Prism could not import the parcels: {error:?}"))?;
    let steps: Vec<Value> = batch
        .commands
        .iter()
        .map(|command| {
            let result = command.apply(&mut graph);
            serde_json::json!({ "result": result, "cadastre": graph.snapshot() })
        })
        .collect();
    Ok(steps.into())
}

/// Makes the blocks and parcels of each plan.
fn parcel_batch(bytes: &[u8]) -> Result<Value, String> {
    let plans: Vec<TownPlan> =
        serde_json::from_slice(bytes).map_err(|error| format!("invalid town plans: {error}"))?;
    let snapshots = plans
        .iter()
        .map(|plan| {
            generate_parcels(&plan.zones, &plan.roads, |at| {
                !plan.unbuildable.contains(&at)
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Prism could not make the parcels: {error:?}"))?;
    serde_json::to_value(snapshots).map_err(|error| format!("failed to serialize parcels: {error}"))
}

/// Combines the polygons of each case, or gives the reason that failed.
fn polygon_batch(bytes: &[u8]) -> Result<Value, String> {
    let cases: Vec<PolygonCase> =
        serde_json::from_slice(bytes).map_err(|error| format!("invalid polygon batch: {error}"))?;
    let results = cases.iter().map(|case| {
        match combine_polygons(case.operation, &case.subject, &case.clip) {
            Ok(rings) => serde_json::json!(rings),
            Err(P2AError::Geometry { code, .. }) => code.into(),
            Err(error) => format!("{error:?}").into(),
        }
    });
    Ok(results.collect())
}

fn read_input(source: &OsStr) -> Result<Vec<u8>, String> {
    if source == "-" {
        let mut buffer = Vec::new();
        io::stdin()
            .read_to_end(&mut buffer)
            .map_err(|error| format!("failed to read standard input: {error}"))?;
        Ok(buffer)
    } else {
        let path = PathBuf::from(source);
        fs::read(&path).map_err(|error| format!("failed to read {}: {error}", path.display()))
    }
}

fn read_land(path: &OsStr) -> Result<ImportedLand, String> {
    import_city_save_json(&read_input(path)?)
        .map(|city| city.land)
        .map_err(|error| format!("Prism could not import world and cadastre: {error:?}"))
}

fn read_history(path: &OsStr) -> Result<ChronoJournal, String> {
    let history: ChronoHistory = serde_json::from_slice(&read_input(path)?)
        .map_err(|error| format!("invalid Chrono history: {error}"))?;
    replay(history).map_err(|error| format!("Chrono could not replay history: {error:?}"))
}

fn write_history(journal: ChronoJournal) -> Result<Value, String> {
    serde_json::to_value(journal.into_history())
        .map_err(|error| format!("failed to serialize Chrono history: {error}"))
}

fn summarize(land: &ImportedLand) -> Value {
    let world = land.mirror.world.snapshot();
    let cadastre = &land.mirror.cadastre;
    let mut summary = serde_json::json!({
        "tick": land.tick,
        "canonicalHash": prism_canonical_hash_v1(&land.mirror),
        "width": world.terrain.width,
        "height": world.terrain.height,
        "geographyEntities": world.geography.entities.len(),
        "parcelIds": cadastre.list_parcels().iter().map(|parcel| &parcel.id).collect::<Vec<_>>(),
        "lineageEvents": cadastre.list_lineage().len(),
    });
    let (name, number) = match land.marker {
        SaveMarker::SaveVersion(number) => ("saveVersion", number),
        SaveMarker::SaveFormat(number) => ("saveFormat", number),
    };
    summary[name] = number.into();
    summary
}
