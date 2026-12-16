# ANA-02: Origin-Destination and Municipal Fiscal Analytics

## Scope

This slice adds a read-only active-road origin-destination matrix and an explicitly conditional municipal cash-flow scenario to the existing Transit Operations panel. It uses authoritative simulation snapshots and derived calculations only. No commands, economic policies, or simulation outcomes are changed.

## Data ownership and interpretation

### Active road demand

- Source: detached copies returned by `TrafficSystem.activeVehicles`.
- Identity: existing origin and destination building IDs on each `TrafficVehicle`.
- Measure: active vehicle count and summed traveler weight for each pair.
- Coverage: road trips currently in flight. Completed `TripOutcome` records do not retain endpoints, and transit passenger journeys are not road OD vehicle trips.
- Display: the 25 pairs with the greatest traveler weight, ordered by weight descending, then origin and destination IDs in deterministic code-unit order.
- Totals: active vehicle count, traveler weight, unique pair count, omitted-pair count and excluded invalid-vehicle count cover the complete input set, not only displayed cells.
- Validation: blank endpoints, non-finite weights, and weights at or below zero are excluded and counted. Output and cell arrays are frozen.
- Performance: aggregation is O(V) in active vehicles plus O(P × 25) bounded top-cell insertion for P unique pairs. The exact grouping map uses O(P) temporary memory; the UI receives at most 25 cells.

### Conditional municipal cash flow

- Source: the live `TreasurySystem.balance` and the latest `EconomySystem.lastSettlement`.
- Cadence: settlements post every 50 ticks through the existing city loop. The view derives the latest posted settlement tick from `ECONOMY_CADENCE.production`; the economy snapshot itself does not gain a timestamp.
- Run-rate: tax revenue plus transit fare revenue, less aggregate facility operating costs, repeated at 1, 3 and 12 settlement-period horizons.
- Liquidity rule: each projected settlement credits the repeated revenue first, then pays up to the cash available, following `EconomySystem.settle`.
- Unpaid costs: reported for the corresponding projected period. They are not accumulated as arrears because no municipal arrears ledger exists.
- Assumptions: the latest tax, fare and operating-cost amounts repeat unchanged, with no intervening player actions or new capital/debt flows. This is a conditional scenario, not a probability-weighted prediction.
- Invalid input: a negative or non-finite treasury balance, revenue or aggregate operating cost makes the forecast unavailable instead of producing invented numbers.
- Before the first settlement (tick 50), the view reports that no settlement has been posted and shows no forecast.

## Player presentation

The Transit Operations panel shows road demand and fiscal output before its empty-transit state, so cities without transit lines can still inspect the analytics. It labels the OD data as in-flight road demand, shows the latest settlement tick and reports cash and any unpaid operating cost at each horizon. Building IDs are HTML-escaped. The collector and renderer keep no core reference beyond collection and do not mutate serialized city state.

## Persistence and boundaries

`TrafficSystem` remains the authority for active road vehicles, `TreasurySystem` remains the authority for current cash, and `EconomySystem` remains the authority for its latest settlement. `TrafficAnalytics` and the forecast helper own no state. Results are derived on demand, absent from transaction checkpoints and save data, and require no save-version reservation or migration. Save V27 is unchanged.

## Verification

Tests pin aggregation, invalid input handling, deterministic tie ordering, the 25-cell display limit with full totals, hand-calculated cash projections, no-arrears behavior, the initial no-settlement state, panel visibility without transit lines, live active-road integration, escaped building IDs, and serialized-core equality before and after analytics collection/rendering.

Local verification on the Windows implementation host with Node v24.23.0:

- Focused traffic and presentation-contract suites: 45 passed, 0 failed.
- `npm run typecheck`, `npm run typecheck:tests`, and `npm run format:check`: passed.
- `npm run lint`: 0 errors and 30 repository warnings; none are in ANA-02 code.
- `npm run verify:fast`: 1,266 tests total: 1,261 passed, 4 failed, 1 skipped. All four failures are asset-policy tests invoking Python; this host resolves `python` to the Microsoft Store execution alias and has no Python interpreter. One test was skipped.
- `npm run build`: blocked at atlas generation by the same missing Python interpreter, before the application bundle is built.
- Synthetic reducer measurement: 50,000 active vehicle records and 50,000 unique pairs, 25 output cells, 2 warm-ups then 8 measured calls; median 24.41 ms, range 17.36–40.94 ms. This is a single-host microbenchmark, not an end-to-end city frame benchmark.

Required GitHub CI and packaging checks remain the merge gate for the build and full verification paths unavailable on this host.
