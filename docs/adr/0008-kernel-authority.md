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
- Emergencies, waste and journeys use cells, and insurance, reconstruction and
  inspections use names. All are told when a building is gone. See the amendments.
- Parcels have no kernel identity, and keep their names. See the amendment.
- The order in which systems go through entities does not change here.

## Amendment of 2026-12-30: one building, two records (KRN-08)

- The building on a lot (what was ordered, and when) and the one that stands on a
  parcel (its floors, wear and state) are one building with one `BuildingId`.
  `Buildings` finds the second by the identity of the first, and no longer by its
  name or outline.
- What takes the place of another building in the same tick is a new building. It
  gets no floors, no age, no insurance claim, no order of inspectors and no repairs
  of the old one, although it can have the same name in saves.
- Saves do not say which records belong together. Opening a city finds out by
  names and outlines, as before, and also by when the building was begun. So
  cities of older versions, where a new building kept the old record, are repaired.
- The two records stay apart. They change at different times, and code that reads
  one rarely needs the other.
- There is no `ParcelId` and no new save format. Parcels with a building, an owner
  or rules keep their names when land is surveyed again, and nothing keeps a
  position in the list of parcels longer than that. New identities and a format
  without the old names would change nothing for players, but each opened city
  would need another migration.

## Amendment of 2026-12-30: a type for each kind of number (KRN-07)

- Firms, orders, shipments, trucks, stops, lines, runs and trips have numbers of
  their own types (`FirmNumber`, `StopNumber` and so on, in
  `city/src/economy/names.rs`). The compiler refuses a line where a stop is wanted.
  Each type reads and writes its own names, so no other code puts them together.
- They are not generational and need no store: their counters never give a number
  out twice, so an old one names nothing. That is what the generation of a
  `BuildingId` is for, as its slots are used again.
- They stay in the order of their names as texts. Another order would change which
  firm is served first, and so the future of every city, for nothing in return.
- Records that keep a name from a save (calls, emergencies, jobs of collectors,
  cars at a curb) keep it. Old saves can have names there that no counter gave.
- What belongs to a building ends with it: `City::settle_buildings` tells the
  insurers, the inspectors and the crews that repair, and `close_firm` the
  households and the economy. So nothing has to look up a stale `BuildingId`.

## Amendment of 2026-12-31: there will be an ECS (KRN-10)

- [ADR 0010](0010-entity-component-system.md) replaces "deliberately not a general ECS". Identities and
  their generations stay as decided here.
