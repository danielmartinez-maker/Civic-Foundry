# Native Engine — Stack 0

## Status

**Transitional / shadow.** The game that players run is the one in Rust ([ADR 0004](../adr/0004-rust-game.md)); this mirror was made for the TypeScript game, which is [retired](../adr/0005-retire-typescript.md). The native engine owns only deterministic migration infrastructure and a normalized copy of Save V9 when explicitly loaded. It also re-encodes and hashes snapshots of 11 domains (world, cadastre, buildings, transportation, population, households, real estate, property markets, economy, services and utilities). It calculates no gameplay, and the game does not load it.

This C++ mirror stays in place for now. CI tests it only when it or its fixtures change. Do not extend it to new domains.

## Toolchain

- C++23
- CMake 3.30+
- vcpkg manifest mode
- MSVC `/W4 /permissive- /EHsc /fp:strict`
- Clang/GCC `-Wall -Wextra -Wpedantic -Wconversion -Wshadow -fno-fast-math`
- GoogleTest + CTest
- Node-API binding for desktop/Node integration

Fast-math is explicitly disabled for native simulation targets.

## Configure and test

From the repository root with `VCPKG_ROOT` set:

```bash
cmake -S cpp -B cpp/build -DCMAKE_TOOLCHAIN_FILE="$VCPKG_ROOT/scripts/buildsystems/vcpkg.cmake" -DCIVIC_BUILD_TESTS=ON -DCIVIC_BUILD_NAPI=ON
cmake --build cpp/build --config Debug
ctest --test-dir cpp/build -C Debug --output-on-failure
```

Sanitizer-capable builds can add `-DCIVIC_ENABLE_SANITIZERS=ON`.

## Boundary

The stable C ABI uses opaque `cf_engine*` handles and caller-owned copies. Every returned `cf_buffer` must be released with `cf_buffer_free`. No STL type, native object pointer, or pointer into internal storage crosses the ABI.

The Node-API module mirrors only batch operations: create/destroy, command batch submission, step, Save V9 load/save, projection input loading, snapshots, events, and domain hashes.

## Command protocol

The native command wire protocol is explicitly versioned. Stack 0 accepts only command envelope version `1`, represented as `{ version, sequence, tick, type, payload }`. Missing or unsupported versions and missing payloads are rejected at the C ABI JSON boundary before a command enters the native engine. The native command queue independently rejects unsupported envelope versions so future native callers cannot bypass the protocol contract.

The executable JSON contracts are recorded in:

- `schemas/commands/command-envelope.schema.json`
- `schemas/events/domain-event.schema.json`
- `schemas/snapshots/kernel.schema.json`
- `schemas/snapshots/domain-hash.schema.json`
- `schemas/persistence/save-v9-native-boundary.schema.json`

## Persistence

Native Save V9 parsing validates the V9 envelope (a historical layer, not the current player save), rejects non-finite numeric state and duplicate local IDs, validates the V9 Urban Fabric reference surface, and preserves the full compatibility envelope. It never serializes native object layouts, caches, or pointers and does not advance `saveVersion`.

## Domain hashes

Hash protocol version `1` sorts JSON object keys, preserves array order, and canonicalizes semantic state before FNV-1a-64 hashing. Equivalent command payload objects therefore hash identically regardless of input property order. The kernel hash is always owned at version 1. A projection with no loaded input reports `unowned` at version 1; a loaded World projection reports an owned version 2 hash, while all other supported loaded projections report owned version 1 hashes. The executable schema lists the exact domain, ownership and version combinations. Ownership here is ownership of the diagnostic hash, not gameplay authority or evidence of independent replay.
