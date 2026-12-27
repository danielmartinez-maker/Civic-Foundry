# ADR 0008: Typed Generational Identity and Arena Stores

- Status: Accepted
- Date: 2026-12-26
- Supersedes: nothing

## Context

The simulation had four identity schemes at once: map cells as building
identity (`building:lot:x,y` derived from the cell), string names sorted by a
`localeCompare` emulation, owner-local counters capped at the JavaScript
safe-integer limit, and an untyped `Number` wrapper. Buildings existed twice
(on lots, and standing on parcels) and land twice (lots and parcels).
Demolishing a home and rebuilding on the same lot re-derived the identical
name, so stale references — damage records, claims — could bind to the new
building. This is Phase 1 of the kernel/simulation overhaul
(`docs/superpowers/plans/2026-12-26-kernel-simulation-overhaul.md`).

## Decision

- Every entity kind gets one typed, generational ID: `(index: u32,
  generation: u32)` packed in a `u64` newtype (`BuildingId`, `ParcelId`, … in
  `engine/prism/city/src/kernel/`). Generation bumps when a slot is reused; a
  stale ID resolves to `None`, never to a different entity. Overflow refuses;
  it never wraps.
- Entities live in arena stores (`Store<T>`: slot vec, free list, generation
  vec, slot-order iteration, O(1) lookup). This is deliberately not a general
  ECS. Exactly one system mutates each store; others read through typed views.
- A map cell is a location, never an identity. A lot has no identity of its
  own; it carries its `ParcelId`. The lot building and the standing building
  are one entity and carry the same `BuildingId`.
- Kernel primitives live in `city` for now; `domain` save types carry the
  packed `u64` at the save boundary. Moving the primitives into `domain`
  waits until cadastre parcels themselves are stored by `ParcelId`.
- Persistence: identity is optional fields in format 1 (`kernelId` on
  buildings, `buildingIdentity` generations/free list), absent meaning
  "assign canonically in saved order", which is truthful for older saves.
  Removing the legacy string fields entirely is a format-2 bump under
  SAVE_FORMAT rule 1 and is its own package; it is not smuggled into this one.
- Scheduling and the command journal are decided direction, implemented in
  KRN-06 (Phase 2), not existing fact. KRN-02's stale TypeScript scope is
  reconciled here: its RNG-audit intent folds into determinism hardening and
  the bounded journal lands with KRN-06; KRN-02's claim row is not edited by
  this phase.
- Saves V9 to V34 and format 1 load. V1 to V8 do not and never did in the
  Rust game; the documents now say so instead of claiming otherwise.

## Consequences

- Demolish-and-rebuild mints a new identity; stale references fail closed.
- Remaining entity kinds (firms, transit, services, utilities, vehicles,
  trips) migrate onto the same kernel in follow-up packages; until then their
  string/counter identity is known debt, named in the roadmap, not hidden.
- Iteration order of existing systems is preserved in this phase; numeric ID
  order replaces `localeCompare` ordering system by system as each migrates,
  with `futures.txt` re-recorded only when development actually changes.
