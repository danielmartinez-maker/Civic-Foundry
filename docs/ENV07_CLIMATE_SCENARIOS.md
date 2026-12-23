# ENV-07 / 90213: Illustrative warming scenarios

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

Open **City → Climate scenario**, enter a tile's Inspector coordinates, and
choose **Now**, **10**, **25**, or **50 years**. The result compares the unforced
baseline and the chosen warming path at the same sample tick. It lists regional
and local air temperature in °C and, for an occupied residential or commercial
building, its additional cooling demand in simulation power units.

## What the estimate holds constant

- The current city, road grid, terrain, land cover and occupied buildings stay
  fixed. There is exactly one ENV-01 exposure probe at the target tick in the
  existing 600-tick calendar, with identical season and seeded wetness on both
  sides of the comparison. The sample uses the same point in the calendar year
  as the current tick. Re-run the comparison after changing the city.
- The unforced path adds nothing. Moderate warming adds 0.04 °C per simulation
  year, high warming adds 0.10 °C. These are illustrative inputs, not real-world
  forecasts. Integer horizons are bounded between 0 and 50 years; the maximum
  forcing is +5 °C, rounded to the exposure model's 0.1 °C precision. A zero
  offset preserves the exact baseline.
- The scenario comparison uses the existing temperature exposure and cooling
  rules, including the 24 °C balance point and 25% cooling cap. The result is not
  power consumption in kWh. No power allocation, emissions, precipitation,
  building growth, hazard, or operating cost is changed or projected.
- This is an on-demand view. It does not add ticking work, take RNG draws,
  advance time or add persistent data. Save V29, native parity, and grid behavior
  are unchanged. The current grid is not controlled by the scenario selection.

## Verification

Run `node --experimental-strip-types --test tests/world-foundation-integration.test.ts`
and `npm run verify:fast`. After `npm run build:typescript`, run
`python tests/smoke/env07_climate_scenario_smoke.py`. The smoke uses both
1600×1000 and 1024×650 viewports and checks keyboard input, bounded comparisons,
the empty/out-of-bounds cases and unchanged saved city state.
