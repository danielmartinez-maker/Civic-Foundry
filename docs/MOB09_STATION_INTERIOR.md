# Metro station interior access (MOB-09)

Inspect a metro station and find **Station interior**. A station starts **Unassessed**; it still works just as before, but its interior has not been checked. Choose **Record stairs-only access**, then use **Install lift** to buy a step-free connection to the platform. The one-time quote is a quarter of the metro station's build price. If the treasury cannot cover the quote, nothing changes. Surface stops have no such controls.

Use **Report lift out of service** when you want to test or model an interruption; **Return lift to service** restores an installed lift without buying it again. The report is manual. There is no new maintenance bill or automatic failure model. The station and metro line continue to run.

## What a new trip can do

- When estimating a trip, select **Avoid known step-free barriers**. Before you assess a station, the same option is labeled **Low-gradient stop approaches only**. New trips for reduced-mobility travelers use the same rules. Board and Alight edges at stairs-only stations or stations with a lift out of service are unavailable. Staying aboard through that station is still possible.
- A transfer at the same station crosses both platform access edges. A transfer between neighboring stops also crosses their street approaches. A good interior is no substitute for a flatter street approach.
- The planner rejects known barriers. It does not certify an unassessed station, another sidewalk, a safe crossing, or a vehicle's accessibility.
- The change applies to new trip plans; riders whose itineraries already entered an existing queue or vehicle keep them. They stay in the normal transit capacity, patience, and fare pipeline and do not pay a second fare just because the lift changes state.

The Transit owner stores a single optional interior condition per metro station using the format-2 reservation for `transit.network.stops[].interiorAccess`. No queue, vehicle, or fare fields were added. Station edits and charges participate in the game journal and browser Undo/Redo. Removing a station removes its access condition along with its existing identity; a replacement starts unassessed.

## Verification

- City regressions: `cargo test -p prism-city station_interior`.
- Exact legacy continuation: `cargo test -p prism-game --test played`.
- Actual built/package contents: `CIVIC_FOUNDRY_GAME=path/to/dist python tests/smoke/rust_station_interior_smoke.py`. The test builds and begins service on a three-stop metro, then checks both boarding and alighting restrictions, a through ride, the one-time charge, outage persistence and recovery at 1600×1000 and 1024×650.
