# Zones for apartments

The residential zone is for houses of up to two stories. With the new apartment zone, the city lets people build homes of up to eight.

## What players do

- Pick **Apartment zone** (key `;`) among the zones and draw it like the others.
- It can also go over houses that stand already, and the residential zone over apartments. Nothing is torn down: that only changes what can be built there next. A parcel with a building keeps its outline, so the zone must cover all of it.
- Under factories and other buildings, zones stay as they are. Over shops, only the [mixed-use zone](ECO08_MIXED_USE.md) can go.

## Rules

- An apartment zone makes its parcels part of district `R5`, whose limits on stories, floor area, distance to the street and parking were already known but not used.
- Developers build apartments if that pays. It takes good access (see [Nearness](URB06_NEARNESS.md)), enough power and water, good services and people who want to live there. In a small town, an apartment zone gets houses.
- Nobody has to ask for an exception to build apartments there, so permits come a month earlier than those for large homes elsewhere.
- Without such a zone, homes are at most rows of houses, even in the best places. The density bonus of the housing policy still allows one step more.
- Land in both zones costs the same as before.

## Where it is

`Zones` in `engine/prism/city/src/zones.rs` owns what each cell is zoned for: a `Zoning`, whose `kind` says who can use it. `District::of` in `city/src/zoning_rules.rs` has the rules. Saves have [`isDense`](SAVE_FORMAT.md#apartments) for such cells.

In 3D, the ground of both zones for homes looks the same.
