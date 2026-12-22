# Prism in Rust

The goal is to move the whole game to Rust. This page records what has moved.
TypeScript stays in charge of everything until a system is switched over: **the
game does not load any Rust code yet.**

## Ported

Everything here matches the game exactly where it has been compared. Gaps are
marked in the table or under Evidence.

| System | Rust, in `engine/prism/world/src/` unless shown | TypeScript, in `src/` |
| --- | --- | --- |
| Terrain generation, soils, plants | `terrain.rs`, `terrain_generator.rs`, `soil.rs` | `world/terrain/`, `world/generation/WorldGenerator.ts` |
| Drainage, watersheds, channels, flood risk | `drainage.rs`, `hydrology.rs` | `world/hydrology/` |
| Districts, neighborhoods, blocks | `geography.rs`, `geometry.rs` | `world/geography/`, part of `world/geometry/` |
| Saved world and parcels: reading and checking | `domain/src/compat/`, `domain/src/world/`, `domain/src/cadastre/` | `save/save.ts`, `world/cadastre/` |
| Parcel split; merge, easement and right of way (**not yet compared with the game**) | `domain/src/cadastre/` | `world/cadastre/CadastralMutationSystem.ts` |
| Road route finding with turns | `domain/src/routing.rs` | `simulation/transportation/MovementAwarePathfindingSystem.ts` |
| Design storms | `flood.rs` | `world/hydrology/FloodModel.ts` |
| Seeded random streams | `random.rs` | `simulation/core/SeededRandom.ts`, `simulation/kernel/RandomStreamRegistry.ts` |

World parts not ported: scenario overrides, imported elevation maps, making new
parcels from roads and zones, climate, and terrain editing. The two crates also do
not share a world yet, so a loaded city cannot be flooded in Rust. After
the world come the rest of the simulation, saves, rendering and the interface.

## Evidence, 2026-12-22

- 69 worlds, 1,500 more district maps, 987 storms and 13,688,149 values were
  identical, bit for bit. Both versions rejected the same 12 bad storms.
- Deliberate mistakes in rounding, neighbour order, channel distance, the random
  stream and shared district borders each make the comparison fail.
- **Not covered:** retrying or rejecting a district split. Rectangular maps never
  need it. Test this when custom scenario borders are ported.

For saves, parcels and routes, [Current save integration](prism/CURRENT_SAVE_INTEGRATION.md)
lists what is compared. Parcel splits are compared with the live game. Merges,
easements and right of way have Rust tests only.

Median of 60 runs, Node 22.24.0, cloud development machine:

| Work | Map | TypeScript | Rust holding the world | Faster |
| --- | --- | ---: | ---: | ---: |
| Storm | Starter, 120 × 72 | 2.84 ms | 0.26 ms | 10.7x |
| Storm | Generated, 400 × 400 | 69.26 ms | 7.39 ms | 9.4x |
| Storm | Mosaic, 400 × 400 | 71.70 ms | 8.61 ms | 8.3x |
| Generate a whole world | 120 × 72 | 42.56 ms | 6.07 ms | 7.0x |
| Generate a whole world | 400 × 400 | 827.90 ms | 117.47 ms | 7.0x |

Storm times include copying the result back to JavaScript. Generation times leave
the world in Rust. The [flood trial](PRISM_FLOOD_TRIAL.md) showed only 1.3 to 1.5
times when the game's objects had to be converted for each storm, so data moves
before calculations do.

## Commands

Install Rust with [rustup](https://rustup.rs). The version is pinned in
`engine/prism/rust-toolchain.toml`.

- `npm run prism:test`: formatting, lint, Rust tests and the exact comparison.
- `npm run prism:bench`: the speed table.

## Rules for the Rust code

- Keep the TypeScript order of operations, including the order cells are visited.
- Use `js_math` for min and max, and `js_number` for `toFixed`. Rust's versions
  treat "not a number", negative zero and ties differently.
- Take `sin`, `cos`, `exp`, `log1p`, `atan2`, `hypot` and `pow` from `host`. It
  calls JavaScript's own `Math`, whose last bit can differ between engines.
  Do not copy V8's sine and cosine: they come from glibc and are LGPL-licensed.
- Keep unsafe code in `abi.rs`, the WebAssembly boundary. `host.rs` only declares
  the imported functions.
