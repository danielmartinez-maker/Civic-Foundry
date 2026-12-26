# Potable water backup frontage (UTL-06 / 95492)

Water plants are still connected to one road component, and every occupied building still gets its original primary component and fair-share allocation first. If a building has an unmet demand and touches a second, distinct component with water left over, the water pass can supply it through that frontage. A lone building never joins two grids or lets another building reach its backup supply. To create a backup in a city, build two independently supplied road runs adjacent to the property on separate sides.

## Allocation and accounting

- The unit is an integer potable water unit per existing 10-tick pass. Available water is participating plants' production plus opening storage, less actual primary delivery. A disconnected plant does not produce or empty its tank.
- After the primary pass, the water owner builds a graph only for unmet buildings with directly reachable spare secondary supply. The allocation maximizes backup delivery within those constraints; its stable component/ID order resolves equal alternatives. Residual edges can retry provisional backup choices but do not model pipes or physical flow through other properties.
- Primary and backup plant withdrawals follow the existing stable plant ID order, satisfying primary volume before any backup volume. For each plant, opening tank + production = local delivery + backup delivery + spill + closing tank. A backup unit appears once in recipient supply and once in its supplying plant withdrawal. Primary zone demand/delivery remains a local diagnostic and does not include backup exports.
- Served water and the service percent use total delivery. The wastewater pass receives actual delivered water as before and independently routes its floor(80%) return; this slice does not change wastewater routes, power, the primary component picker, or finance. Backup is not a guarantee of fully served demand or separate physical mains.
- Select a water facility to see its last measured backup delivery and the tick when it was measured; this line is pending until the next pass after placement or load. Reading it cannot alter the city.

## Persistence and checks

The existing V28 save fields and units are unchanged. The pass reports are derived and not persisted; a reloaded city recomputes backup flow from the existing road geometry, buildings, and water inventories. The water invariant checks that both the per-building and plant backup ledgers separately reconcile to the same pass total and never exceed delivery.

Run `node --experimental-strip-types --test tests/core-city-loop.test.ts` and `npm run verify:fast`. The focused cases include a hand-computable spare-grid transfer, three-grid contention with reassignment, an isolated property, route loss and restoration, wastewater integration, adversarial accounting, V28 continuation, and 2,700 homes across 12 independent competing districts. Run `npm run build:typescript` and `CIVIC_FOUNDRY_CHROMIUM=/path/to/chromium python tests/smoke/utl06_water_backup_smoke.py` to verify the inspector on the built app.

Explicit easements, shared infrastructure failures, dedicated pipes, plant isolation controls, and other resource networks remain outside this slice.

In the live Rust city (#953), service and monthly zoning/attractiveness ratings preview the same potable-water allocator, accounting for tank levels, outages, drought and backup frontage. This preview neither consumes stored water nor charges customers; the scheduled committed pumping pass alone changes the tanks, wastewater queues and associated billing. Save fields and migration are unchanged.
