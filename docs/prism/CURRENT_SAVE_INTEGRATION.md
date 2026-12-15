# Prism current-save integration

The Prism Rust workspace preserves the verified P0/P1 substrate and P2A world and cadastre mirror from PR #158. Its integration branch starts from current Civic Foundry and includes current save inputs in the Linux and Windows gates.

## Inspect a city save

From the repository root, run:

```sh
cargo +1.98.0 run --locked --manifest-path engine/prism/Cargo.toml -p prism-domain --bin prism-city-inspect -- city.json
```

Use `-` in place of the filename to read JSON from standard input. The inspector validates the world and urban fabric data, then reports the save version, tick, spatial dimensions, parcel IDs, lineage count, and canonical spatial hash. It recognizes the exact game-version pairs for saves V9 through V15. Gameplay and the current save envelope remain owned by the existing runtime. The hash covers the world and cadastre projection.

The compatibility test generates its saves through the current TypeScript serializers and covers a played city, a committed parcel split, reload, and rejection of malformed inputs. Run it after building the inspector:

```sh
cargo +1.98.0 build --locked --manifest-path engine/prism/Cargo.toml -p prism-domain --bin prism-city-inspect
node --experimental-strip-types tests/prism-current-save.test.mjs engine/prism/target/debug/prism-city-inspect
```

Append `.exe` to the binary path on Windows.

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

This spatial history is a first Chrono-Lattice slice. Complete-city checkpoints, typed deltas for other domains, crash-consistent segment storage, retention, and production Save migration are separate remaining gates.

## Movement-aware routing

The inspector accepts `--route-batch <routes.json|->`. A batch provides the reference `RoutingTopology` state and arc arrays in their existing sorted order, plus `queries` with `from`, `to`, and a vehicle `permissions` mask. Prism builds adjacency once per batch and uses a binary heap for pathfinding. Results include junctions, carriageways, turn movements, and cost. An unreachable destination yields `null`.

The routing parity suite compares complete paths against the current game on a played grid and verifies equal-cost turn selection, vehicle permissions, and unreachable routes. This slice uses static traversal and turn costs. Native topology ownership, dynamic traffic costs, congestion, and multimodal routing are later transportation work.
