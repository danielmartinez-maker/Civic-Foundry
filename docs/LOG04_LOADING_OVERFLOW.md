# Last-mile loading overflow (LOG-04)

Open **Economy → Freight receiving windows → Full loading bays**. The default is **Unload on street (default)**. **Return cargo and retry** avoids ordinary street unloading when designated bays remain full at the existing patience boundary.

- A truck holds its actual shipment and fleet slot while waiting for the final road edge, as before. The existing boundary remains 24 ticks beyond rounded free-flow ticks of that edge; the threshold is final-edge progress, not a new independent clock.
- The receiving-hour rule still pauses the wait while firms are closed. Trucks do not book a bay or settle cargo before receiving opens.
- Parking remains the only owner of designated bay capacity, actual holders and release ticks. A free bay takes the shipment normally. No designated loading bays means ordinary receiving as before; zero-road shared frontage and regional gateway exports are unaffected.
- If the bays are still full at the existing threshold, the opt-in choice ends the simulated trip through the existing freight cancellation and order retry path. The truck slot is released; goods from a local sender return to its real stock and sector books, and the unchanged order waits for dispatch again. Outside-region goods use the existing cancellation semantics. Neither delivery income nor receiver stock is booked, no loading hold is taken, and no independent physical return route is added.
- Retry obeys existing freight priority, route, supplier, capacity and warehouse admission. A full bay can therefore delay the same order into a future dispatch round. This option trades less curbside unloading at designated locations for possible longer shortages.

The only new persisted state is optional format-2 `economyDomain.freightVehicles.loadingOverflow`: `returnAndRetry`. The legacy mode `streetFallback` is omitted; unrecognized modes or opt-in data in earlier formats are rejected. The typed City edit is journaled. Existing vehicles, orders, parking reservations and in-flight delay remain their existing state owners. No save-format bump.

Native checks use the precise last-edge threshold, a saved waiting fleet, actual parking reservations that saturate and release two designated bays, a real returned and redispatched local order, exact cargo/sector/ledger and replay, and default/free/absent/gateway/shared-frontage cases. Run `cargo test -p prism-city loading_overflow` from `engine/prism`. The packaged browser check `python tests/smoke/rust_loading_overflow_smoke.py` exercises actual policy selection, independent freight settings, undo/redo and exact reload at both viewport sizes.

Further LOG-04 work remains: actual rail/port transfers, intermodal terminal infrastructure, routing and last-mile service classes.
