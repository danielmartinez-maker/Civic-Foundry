# Prism current-save integration

The `prism-domain` crate in `engine/prism/domain` reads the world, land parcels, roads and money of a saved city, edits parcels, and finds road routes. TypeScript stays in charge, and the game does not load it. See [Prism in Rust](../PRISM_RUST.md) for overall status.

## Inspect a city save

From the repository root, run:

```sh
cargo +1.98.0 run --locked --manifest-path engine/prism/Cargo.toml -p prism-domain --bin prism-city-inspect -- city.json
```

Use `-` in place of the filename to read JSON from standard input. The inspector validates the world, urban fabric, roads and treasury data, then reports the save format or version, tick, spatial dimensions, parcel IDs, lineage count, and canonical spatial hash. It reads save format 1 and the numbered saves V9 through V34, and refuses mixed, invalid and newer save markers as the game does. Gameplay and the current save envelope remain owned by the existing runtime. The hash covers the world and cadastre projection.

The compatibility test generates its saves through the current TypeScript serializers and covers a played city in all 27 formats, a committed parcel split, reload, and rejection of malformed inputs. Prism is stricter than the game in one tested case: it refuses a parcel history tick of 2^53 or more. This command builds the inspector and runs the test:

```sh
npm run prism:test:saves
```

## Authority handoff

The current runtime owns terrain, geography, hydrology, flooding, and cadastre. Prism's import builds derived indexes and validates spatial state alongside that runtime. Current main also has a separate native C++ migration control plane. Rust Prism is tracked separately and leaves its C++ authority ledger untouched.

The land handoff needs an application bridge with one writable owner per domain. It must preserve parcel IDs, zoning and building references, property history, deterministic continuing saves, and rollback after a failed edit. Geography and cadastre can advance independently of flood and hydrology computation. Once those gates are verified on the same gameplay scenario, the application can select a native owner and retire its superseded paths.

## Spatial checkpoints and replay

Prism can write a versioned JSON spatial checkpoint from a supported city save, append ordered cadastral edits, and replay the resulting history:

```sh
prism-city-inspect --checkpoint city.json > history.json
prism-city-inspect --append history.json edits.json > next-history.json
prism-city-inspect --replay next-history.json
```

Place the built inspector on your path or use its full path. The edits file contains an array of records with `sequence` (`tick`, `phase`, `ordinal`) and a typed `command`. Supported commands are split, assemble, create easement, remove easement, and dedicate right of way. Sequence order is strict. A rejected batch emits no replacement history.

The checkpoint carries the world/cadastre hash. Each committed event carries its resulting cadastre hash. Replay validates the checkpoint and executes each edit in order before it returns a state. A journal can continue at the same simulation tick with a higher phase or ordinal. The tests compare a native split/replay with the actual live game’s cadastral mutation service.

The inspector also accepts `--edit-batch <edits.json|->`, with a `cadastre` and a list of `commands`. It reports each result and the parcels after it, including refused edits. The parcel tests use it to compare random edits with the game; [Prism in Rust](../PRISM_RUST.md#evidence-2026-12-22) gives the results. `--polygon-batch <polygons.json|->` does the same for combining polygons, and `--parcel-batch <plans.json|->` for making parcels from roads and zones.

This spatial history is a first Chrono-Lattice slice. Complete-city checkpoints, typed deltas for other domains, crash-consistent segment storage, retention, and production Save migration are separate remaining gates.

## Movement-aware routing

The inspector accepts `--route-batch <routes.json|->`. A batch provides the reference `RoutingTopology` state and arc arrays in their existing sorted order, plus `queries` with `from`, `to`, and a vehicle `permissions` mask. Prism builds adjacency once per batch and uses a binary heap for pathfinding. Results include junctions, carriageways, turn movements, and cost. An unreachable destination yields `null`.

The routing parity suite compares complete paths against the current game on a played grid and verifies equal-cost turn selection, vehicle permissions, and unreachable routes. This slice uses static traversal and turn costs. Native topology ownership, dynamic traffic costs, congestion, and multimodal routing are later transportation work.
