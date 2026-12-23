# Prism current-save integration

The `prism-domain` crate in `engine/prism/domain` reads the world, land parcels, roads, zones, buildings, utilities, services, calls, junctions, cars, residents, households, businesses and money of a saved city, and edits parcels. The game opens saves through it. See [Prism in Rust](../PRISM_RUST.md) for overall status.

## Inspect a city save

From the repository root, run:

```sh
cargo +1.98.0 run --locked --manifest-path engine/prism/Cargo.toml -p prism-domain --bin prism-city-inspect -- city.json
```

Use `-` in place of the filename to read JSON from standard input. The inspector validates the world, urban fabric, roads, zoning, building and treasury data, then reports the save format or version, tick, spatial dimensions, parcel IDs, lineage count, and canonical spatial hash. It reads save format 1 and the numbered saves V9 through V34, and refuses mixed, invalid and newer save markers. The hash covers the world and cadastre projection.

## Spatial checkpoints and replay

Prism can write a versioned JSON spatial checkpoint from a supported city save, append ordered cadastral edits, and replay the resulting history:

```sh
prism-city-inspect --checkpoint city.json > history.json
prism-city-inspect --append history.json edits.json > next-history.json
prism-city-inspect --replay next-history.json
```

Place the built inspector on your path or use its full path. The edits file contains an array of records with `sequence` (`tick`, `phase`, `ordinal`) and a typed `command`. Supported commands are split, assemble, create easement, remove easement, and dedicate right of way. Sequence order is strict. A rejected batch emits no replacement history.

The checkpoint carries the world/cadastre hash. Each committed event carries its resulting cadastre hash. Replay validates the checkpoint and executes each edit in order before it returns a state. A journal can continue at the same simulation tick with a higher phase or ordinal.

The inspector also accepts `--edit-batch <edits.json|->`, with a `cadastre` and a list of `commands`. It reports each result and the parcels after it, including refused edits. `--polygon-batch <polygons.json|->` does the same for combining polygons, and `--parcel-batch <plans.json|->` for making parcels from roads and zones.

This spatial history is a first Chrono-Lattice slice. Complete-city checkpoints, typed deltas for other domains, crash-consistent segment storage, retention, and production Save migration are separate remaining gates.
