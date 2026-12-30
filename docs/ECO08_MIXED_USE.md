# Homes above shops

## What players do

- Pick **Mixed-use zone** (the key `` ` ``) among the zones and draw it like the others.
- It can also go over shops and offices that stand already, and the commercial zone over mixed buildings. Nothing is torn down: that only changes what can be built there next.

## Rules

- Developers build two kinds there, if that pays: one for a main street, with room for 32 people and 10 jobs, and with good access a larger one for 80 people and 24 jobs. Either demand is enough, that for homes or that for shops.
- People rent and buy the homes like any other. A shop or an office opens below, never a warehouse. The home and the firm share the address, but each has its own books.
- Parks, libraries, noise, schools and prices count for these homes as for others, and they come before shops when power or water runs short.
- Owners pay the commercial property tax for the whole building.
- If the building goes, its people look for another home and its firm for other premises.
- The parcels are part of district `MU4`, with up to eight stories. Nothing uses `MU8` yet, which allows more.

The buildings look like those for shops, as they have no pictures of their own.

## Saves

`isDense: true` with the zone `commercial` marks such a cell. Before, that made a save invalid. Buildings can have the kinds `main_street_mixed_use` and `podium_mixed_use`. Older versions of the game refuse saves with either. The format stays 2.

## Where it is

`Zoning::Mixed` in `engine/prism/city/src/zones.rs`, `Lot::takes` in `city/src/lots.rs` for what fits a zone, and `Definition::has_homes` in `city/src/building_types.rs`, which everything about homes asks instead of the zone. Tests are in `city/src/city/mixed_use.rs`.
