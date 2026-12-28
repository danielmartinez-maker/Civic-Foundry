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

- An entity kind on the kernel has one typed, generational ID: a slot and a
  generation, 32 bits each, packed in a `u64` (`Id<K>` in
  `engine/prism/city/src/kernel/`). The generation goes up when a slot is used
  again, so a stale ID names nothing, never another entity. A slot whose
  generation cannot go up any more is not used again.
- Identities come from an arena store (`Store<K, V>`: slots, generations and a
  free list; iteration in the order of the slots, lookup in O(1)). This is
  deliberately not a general ECS. Exactly one system changes each store.
- Buildings on lots are the first kind. `Buildings` owns their `BuildingId`s.
  A map cell is a location, not an identity.
- Kernel types live in `city`. The save types in `domain` carry the packed
  `u64`.
- Identity is saved in optional fields of format 1: `kernelId` of a building and
  `buildingIdentity`. In older saves, buildings get identities in the order of
  the save. Identities that contradict each other are refused. Removing the old
  names from saves needs a new format under rule 1 of `docs/SAVE_FORMAT.md` and
  is KRN-08.
- The scheduler and the command journal come with KRN-06. KRN-02's old
  TypeScript scope is covered by them; its claim is not changed here.
- Saves V9 to V34 and format 1 load. V1 to V8 never did in the Rust game, and
  the documents now say so.

## Consequences

- A demolished building's `BuildingId` stays stale, also after a city is saved
  and opened.
- Nothing refers to buildings by `BuildingId` yet. Emergencies, waste and
  journeys still use cells, and are told when a building is gone; insurance,
  reconstruction and inspections still use names. KRN-07 moves them.
- Parcels have no kernel identity yet. A position in the list of parcels is
  not one, because it changes when land is surveyed again. KRN-08 gives them a
  store, and merges the buildings on lots with those that stand on parcels.
- The order in which systems go through entities does not change here.
