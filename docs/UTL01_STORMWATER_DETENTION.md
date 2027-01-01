# Stormwater detention preview

Open **City → Stormwater detention**. Enter coordinates or inspect a tile and choose **Use inspected tile**. Use a dry site away from occupied lots, paved roads and modeled channels. Set the storm rainfall (0–300 mm), duration (1–24 hours) and empty storage (0–100,000 m³), then **Compare detention**. Only maps up to 20,000 tiles are supported.

The report compares the same storm with no basin and with your proposal. It shows the mapped contributing area, how much runoff reaches the inlet, what stays in storage, what bypasses it, and what reaches the named outlet. Compare a few sites before assuming a bigger basin will help: an inlet can only capture water that reaches it. An upstream channel that retains or spills runoff can leave less water for the basin.

## Model and limits

The existing World routing pass applies soil infiltration and the current city seal mask to rainfall, then routes the remaining water in cached D8 receiver order. At the proposed inlet the basin holds the smaller of storage capacity and arriving runoff. The rest follows exactly the same receiver and channel rules as before. Captured water is included in retained volume, not counted twice. Both passes preserve the same rainfall and infiltration. Each satisfies rainfall = infiltration + retained + overbank + map-model export, to floating-point precision.

The volume at the mapped outlet is measured as it reaches the endpoint, after storage when the inlet is at that same tile. This is neither a flow rate nor a total for the nearest river. Existing channel rules can hold water or create overbank flooding before it gets there. The preview does not simulate peak flow, drawdown, construction, maintenance, site suitability or live flood events. It changes no city state or save data. Rerun after changing ground, roads or buildings.

## Verification

- `cargo test --locked -p prism-world detention`: hand-checked inlet and outlet volumes, downstream overbank effects, zero storage/zero rain, and a generated catchment with invalid-input refusals.
- `python tests/smoke/rust_detention_smoke.py` on a packaged build: keyboard access, inspection coordinates, captured volume, stale inputs and reload, two viewport sizes, and unchanged save.

- The first hosted Rust and Windows build passed. Portable acceptance reproduced stale comparison results when opening a city through the direct load API. The common city-opening path now invalidates storm and warming results, including when starting a different map. The regression retains the exact prior numeric and save assertions and additionally verifies the existing surface report and new-city opening.
