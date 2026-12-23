# ENV-01 / 78465: Seasonal heat and cooling load

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

Inspect an empty tile or a building to see its season, regional air temperature,
surface wetness and modeled local air temperature. The land-cover line shows why
a paved neighborhood reads hotter than nearby grass, trees or open water.
Occupied homes and shops show the estimated cooling load at the inspected
temperature; their power-service percentage still reflects the last utility pass.
Reserve power capacity or preserve nearby unpaved cover ahead of summer demand.

## Model and ownership

- The north-temperate season follows the existing 600-tick household calendar.
  Winter starts at tick 0, spring at 150, summer at 300, and autumn at 450.
  A continuous annual temperature curve has its extrema near the middle of winter
  and summer. The saved terrain preset and seed shift the temperature normal.
  The facade reuses the unchanged road-surface wetness function; wet weather
  cools reference air by up to 2 °C. There is no independent rain sequence.
- `WorldFoundation` combines each cell's elevation with equally weighted land
  cover in a 3 × 3 neighborhood (valid cells only at map edges). A road or
  occupied building replaces underlying vegetation for this estimate, while
  open water, forest, wetland, grass and scrub have distinct cooling values.
  Removing a road or losing an occupied building exposes underlying cover again.
  This is a simplified city-planning model, not a physical weather forecast or
  human heat-index estimate.
- The live facade samples road/building owners and builds one occupied-cell index
  per utility evaluation. No city-wide raster is regenerated and each query
  touches at most nine physical cells. `UtilitySystem` remains the only power
  capacity/demand allocator. Occupied residences and commercial buildings add 2%
  of catalog power demand per degree above 24 °C, capped at 25%, with load
  quantized to hundredths of existing utility units. Constructing and
  industrial buildings do not add cooling load. Disconnected occupied buildings
  add to demand but not served power. Production, component choice, water and
  wastewater use their existing rules; downstream effects through the existing
  power-service ratio are intentional.
- There are no new persisted values or kernel RNG draws. The existing power and
  service snapshot stores the result of the last utility pass. Save V28 layout,
  hydration and checkpoints are unchanged. Current temperature comes from the
  same saved tick, seed, terrain, roads and buildings after loading. The frozen
  legacy oracle has no weather-dependent power demand.

## Verification

`node --experimental-strip-types --test tests/world-foundation-integration.test.ts`
covers the exact season boundaries, unchanged wetness, terrain/cover order,
demolition, balanced service and load cap, water isolation, read-only inspection,
frozen legacy demand and next-pass Save V28 replay.

After `npm run build:typescript`, run
`python tests/smoke/env01_seasonal_heat_smoke.py` (set
`CIVIC_FOUNDRY_CHROMIUM` if needed). It opens the compiled game's real tile
inspector at two viewports and verifies paved-vs-open air, cooling power and a
save/load round trip.

Long-horizon climate forcing scenarios, emissions feedback, HVAC stock,
heating demand, zoning overlays and visual weather effects are outside this slice.
