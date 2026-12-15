use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use prism_domain::canonical::hash::prism_canonical_hash_v1;
use prism_domain::compat::city_save::import_city_save_json;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    const USAGE: &str = "usage: prism-city-inspect <save.json|->";
    let mut args = env::args_os().skip(1);
    let source = args.next().ok_or(USAGE)?;
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    let bytes = if source == "-" {
        let mut buffer = Vec::new();
        io::stdin()
            .read_to_end(&mut buffer)
            .map_err(|error| format!("failed to read standard input: {error}"))?;
        buffer
    } else {
        let path = PathBuf::from(source);
        fs::read(&path).map_err(|error| format!("failed to read {}: {error}", path.display()))?
    };

    let city = import_city_save_json(&bytes)
        .map_err(|error| format!("Prism could not import world and cadastre: {error:?}"))?;
    let world = city.mirror.world.snapshot();
    let cadastre = &city.mirror.cadastre;
    let summary = serde_json::json!({
        "saveVersion": city.save_version,
        "tick": city.tick,
        "canonicalHash": prism_canonical_hash_v1(&city.mirror),
        "width": world.terrain.width,
        "height": world.terrain.height,
        "geographyEntities": world.geography.entities.len(),
        "parcelIds": cadastre.list_parcels().iter().map(|parcel| &parcel.id).collect::<Vec<_>>(),
        "lineageEvents": cadastre.list_lineage().len(),
    });
    println!("{summary}");
    Ok(())
}
