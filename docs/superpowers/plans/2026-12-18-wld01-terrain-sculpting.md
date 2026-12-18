# WLD-01 / 52993 implementation plan

**Spec:** `docs/superpowers/specs/2026-12-18-wld01-terrain-sculpting-design.md`.

**Goal:** Paid, deterministic, transactional raise/lower/level commands on existing regional maps.

**Architecture:** Preserve shared terrain/hydrology facades and replace validated immutable backing state. WorldFoundation owns edits; SimulationCore coordinates guards and treasury. Save V31 persists edit revision and original construction permissions. No new TypeScript files, dependencies, tooling or native changes.

- [x] Add failing owner tests in `tests/world-terrain.test.ts`; implement construction-permission provenance, stable state identity, candidate adoption and lightweight checkpoints in TerrainField/TerrainGrid/HydrologyModel.
- [x] Add failing world/core tests for literal 900 m³ / $3,700 fill and $1,900 cut, clipping/leveling, depth/occupancy/parcel bounds, stale/no-op/insufficient-funds rejection, deterministic drainage and rollback. Implement WorldFoundation quote/edit APIs, core transaction boundary, world-first checkpoints and water-intake cache invalidation.
- [x] Add failing V31 tests, implement the reserved wrapper/migration and validation, update version manifests and latest-version expectations, and mark the allocation landed with the serializer.
- [x] Add failing presentation tests and terrain inspector controls with drafts/quotes, plus GPU terrain-revision cache invalidation. Preserve other claimed hunks.
- [x] Run focused tests, formatting check, verify:fast, build and the dedicated inspector smoke. Record 120×72 edit/checkpoint evidence and independent code review.
- [x] Update canonical docs and REVIEW evidence, open the focused PR, integrate after live protections/checks, verify main and publish completion before WLD-02 implementation.
