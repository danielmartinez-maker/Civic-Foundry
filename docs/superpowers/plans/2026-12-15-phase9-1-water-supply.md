# Phase 9.1 — Water Supply Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the water half of the lumped utility model in the **live core only** with an explicit, conserved, integer-unit water-supply pass — per-facility production + bounded storage over today's road-component zones, pro-rata integer apportionment — persisted in a new save version, guarded by a kernel invariant and the transaction checkpoint, and visible read-only in the Inspector. The frozen V7 oracle keeps today's behaviour byte-for-byte.

**Architecture:** New `WaterSupplySystem` folded into `src/simulation/utilities/UtilitySystem.ts` (no new file, AGENTS.md rule 11), installed only on the live `SimulationCore` beside `households` (`src/simulation/core/SimulationCoreBase.ts`). It reads placed `water` facilities from the existing `UtilitySystem` (which stays the facility owner), owns only per-facility storage levels keyed by facility id, and advances as kernel system `water-supply` every 10 ticks after `legacy-v7-city`, writing the water half of the existing `utilitySnapshot` so every current consumer (HUD, Inspector, development gates, attractiveness) works unchanged. Power and landfill keep the legacy lumped evaluation in this slice.

**Tech Stack:** Strict TypeScript (ES modules), Node built-in test runner (`node --experimental-strip-types --test`), existing `snapshot()`/`restore()` validate-before-commit pattern, kernel systems/invariants and the authoritative transaction checkpoint.

**Spec:** `docs/superpowers/specs/2026-12-15-phase9-infrastructure-networks-design.md` (Phase 9 design; §5.5 is the normative 9.1 pass, §13 lists the open questions — Q1/Q3/Q4/Q6 are the ones this plan assumes answers for, recorded under Design decisions).

## Global Constraints

- **Save version:** this plan targets **V25 (or the next free version at implementation time)**. At planning time (base HEAD `36de2a9fd80a9d3e08a47ce56956ba2edddcc789`) `serializeCore` ends at Save V24 (`src/save/save.ts:62-69`, game version `0.24.0-signal-timing`). Re-read the then-current version from `serializeCore`; call it `N`, ship `N+1`. Do not hard-code 25 if it has moved.
- **Legacy oracle untouched.** `LegacySimulationCore` must produce byte-identical saves before and after this slice. All new behaviour is live-core-only (precedents: `CivicInstitutionSystem` installed at `SimulationCoreBase.ts:321-322`, `FirmAccountsSystem` at `:342-343`, households field at `:246`). Do not change the meaning of `UtilitySystem.evaluate` for power/landfill, and do not change its water math either — the live pass *overwrites* the water half of the snapshot after the legacy tick (see Determinism risks for the ordering argument).
- **Integer units only.** Every persisted or pass-carried flow/level is a safe integer (demand units as in `BuildingDefinition.waterDemand`, `src/data/buildings.ts:13`). Validate with `Number.isSafeInteger` at every restore/hydration boundary; reject, never clamp or normalize. Ratios remain derived floats and are never authority.
- **One owner.** `UtilitySystem` owns facility existence/placement; `WaterSupplySystem` owns storage levels and pass output. UI/rendering read through typed core getters only (AGENTS.md rules 2–3).
- **No new TypeScript files** (AGENTS.md rule 11, `cpp:ts-count:guard`). Every file below already exists.
- **Validate before commit.** `restore()` builds the complete replacement map and validates facility references before swapping (archetype: `FirmAccountsSystem.restore`, `src/simulation/economy/EconomyScheduler.ts:375-401`; snapshot sorted by id at `:367`).
- **Stable ordering:** facility and building iteration sorted by id (`localeCompare`/ordinal); no `Object.keys` order dependence, no `Math.random`, no wall-clock (AGENTS.md rule 1). This slice draws no RNG at all.
- **No new money movement.** Construction debit (`UtilitySystem.ts:84`) and treasury operating-cost settle (`LegacySimulationCoreBase.ts:974`) are unchanged; no tariff work (spec Q8).

## Evidence: the water model today

All line numbers verified against `origin/main` at `36de2a9f` (planning time).

| What | Where | Notes |
|---|---|---|
| Facility catalogue: `water` capacity 150, construction 12,000, operating 170 | `src/data/utilities.ts:10-14` | The only water tuning that exists. `UtilityFacilityType = 'power' \| 'water' \| 'landfill'` at `:1`. |
| Facility store, placement gates, `facilityRevision`, blind `restore()` | `src/simulation/utilities/UtilitySystem.ts:61-107` (`placeFacility` `:77-88`; revision `:67-69`, bumped at `:85,:103`) | `restore` currently trusts its input — hydration validation lives in the legacy save layer (`src/save/saveLegacy.ts:250`). |
| Road-component topology (derived per call, never cached) | `UtilitySystem.ts:25-59` (`buildRoadComponentIndex`), called at `:110` | Cache key material for Task 2: `RoadSystem.geometryRevision` (`src/world/roads/RoadSystem.ts:19-22`, bumped `:63-64,:73-74`, and on restore `:82-83` — monotonic even when `revision` rewinds, `:21`). |
| Capacity summed per component; buildings assigned to best adjacent component | `UtilitySystem.ts:111-142`, `bestComponent :181-183` | Orphan facility (road gone) contributes 0 (`:113-117`). Assignment tie-break: higher capacity, then lower component id (`:182`). |
| Pro-rata float rationing — the behaviour 9.1 must reshape, not silently change | `UtilitySystem.ts:144-179` (ratio at `:152-153`; demand-0 ⇒ ratio 1) | Total demand counts **all** occupied buildings (`:127-130`); production counts only connected facilities (`:160-161`). |
| Demand input: integer `waterDemand` per occupied legacy building | `src/data/buildings.ts:12-13,33-121`; `definitionForBuilding` `src/simulation/buildings/BuildingSystem.ts:28`; `occupied()` `:110-111` | `BuildingV2` area demand exists elsewhere (`src/simulation/buildings/BuildingMetrics.ts:67-68`) and is **not** consumed here — Q7, out of scope. |
| Legacy evaluation cadence + consumers of the ratios | `LegacySimulationCoreBase.ts:786-795` (every 10 ticks), `:923-925` (every 50), demand `:952-960`, attractiveness cap `:1007-1011`, service demand `:820-831` | The live pass must run after `legacy-v7-city` in the same tick to be freshest (Task 3). |
| Live-core composition points | Fields `SimulationCoreBase.ts:226-249` (`households` at `:246`); installs `:321-363`; invariants `:429-477` (civic `:442-465`); household wiring methods `:1158-1196` | Mirror these. Note there are two `SimulationCore` classes: the live one in `SimulationCoreBase.ts:212` and the outer subclass/`registerUrbanFabricSystems` in `src/simulation/core/SimulationCore.ts:69,113-185`. |
| Kernel system registration precedent | `SimulationCore.ts:151-174` (`households.registry` every 1 tick, `households.finance`/`life-cycle` after it, all `after: ['legacy-v7-city']` or chained) | Cadence due-rule: `src/simulation/kernel/KernelTypes.ts:22-25` (`tick % every === 0`, tick 0 due). |
| Transaction checkpoint | `src/simulation/core/AuthoritativeTransactionCheckpoint.ts:24` (utilities capture), `:28` (utilitySnapshot), `:74-84` (recent-slice captures), `:107,111` (restores), `:155-156` (households restore) | Participant registered at `SimulationCore.ts:75-79`. |
| Save chain + templates | `src/save/save.ts:62-69`; field-adding version `src/save/saveV9.ts:1019-1057` (V21); strip-on-migration `saveV9.ts:1689-1735` (V24); legacy facility persistence `src/save/saveLegacy.ts:40,129,178,250` | New version adds top-level `waterSupply` (spec §7). |
| Invariant validator precedents | `validateCivicInstitutions` assembled from snapshots, `SimulationCoreBase.ts:442-465`; storage-bound style in `src/simulation/services/ServiceFacilitySystem.ts:1009-1011` (landfill cap) | Pure check over public snapshots only. |
| UI today | HUD water meter `src/ui/Hud.ts:68-69`; building line `src/ui/Inspector.ts:364-365`; facility card (id + static sentence only) `Inspector.ts:407-413`; typed getter precedent `signalTimingAt` `SimulationCoreBase.ts:670-673`; tools `src/app/GameApp.ts:92-94`, `src/ui/ToolController.ts:73-75` | Task 7 touches the facility card + getter only. |
| Tests pinning today | `tests/core-city-loop.test.ts:40-55` (direct `UtilitySystem` unit), `:97-124` (live core ratios = 1 with managed utilities); save patterns `tests/save-v9.test.ts:262-270,419-470,593-650`; checkpoint pattern `tests/compound-mutation-rollback.test.ts:116-146`; presentation `tests/presentation-contract.test.ts:22-65` | Task 1 extends `:40-55`; Tasks 3–7 extend the others. |
| Docs pinning the current version | `README.md:41`; `docs/ARCHITECTURE.md:240-245,265`; `docs/SAVE_FORMAT.md:1-8`; `docs/TESTING.md:185-200,377`; `docs/wiki/Glossary.md:79`; smokes `tests/smoke/phase6_smoke.py:120-121,155`, `tests/smoke/urban_fabric_smoke.py:133-134` | Task 9. |

Out of scope: explicit pipe assets and placement tools (spec Q3), power/wastewater/stormwater/telecom networks (later slices), source yield from terrain (Q5), priority rationing (Q4), condition/failures/staffing (Q9), tariffs (Q8), `BuildingV2`/household/firm demand drivers (Q7), renderer overlays, C++/Prism changes (`src/native/` contains no utility projection at base HEAD — grep-verified), and any change to `UtilitySystem.evaluate` legacy behaviour.

## Design decisions

Assumptions made where the spec leaves product-owner questions open. If the PO answers differently, the named task is where the change lands.

- **Q1 (order):** water first, per spec §3. **Q3 (pipes):** implicit road-corridor distribution in 9.1. **Q4 (rationing):** pro-rata shape, integer-exact (§5.4 of the spec). **Q6 (storage):** `storageCapacityPerFacility = 150` units; newly placed and migrated facilities start **full**. **Q5/Q7/Q8/Q9:** deferred as listed in Out of scope.

**Owned state (in `WaterSupplySystem`, `UtilitySystem.ts`):**

```ts
export type WaterFacilityState = Readonly<{ facilityId: string; storageUnits: number }>;
export type WaterSupplySnapshot = Readonly<{ facilities: readonly WaterFacilityState[] }>; // sorted by facilityId

export type WaterSupplyPass = Readonly<{
  tick: number;
  perBuilding: Readonly<Record<string, Readonly<{ demandUnits: number; deliveredUnits: number; ratio: number }>>>;
  facilities: readonly Readonly<{
    facilityId: string; productionUnits: number; deliveredUnits: number;
    spilledUnits: number; storageUnits: number;
    zoneDemandUnits: number; zoneDeliveredUnits: number;
  }>[];
  productionUnits: number; deliveredUnits: number; unservedUnits: number; spilledUnits: number;
}>;
```

**Tuning (`src/data/utilities.ts`):**

```ts
export const WATER_SUPPLY_RULES = Object.freeze({
  passIntervalTicks: 10,
  storageCapacityPerFacility: 150,
});
```

Production per pass reuses `UTILITY_DEFINITIONS.water.capacity` directly — no second source of truth.

**The pass** (`advance(tick, buildings)`, spec §5.5): sync storage records to the current water-facility list (new facility ⇒ full storage; vanished facility ⇒ record pruned); get/c cached road-component index keyed by `(roads.geometryRevision, utilities.facilityRevision)`; per facility sorted by id, `production = connected ? capacity : 0`, `available = storageBefore + production`; assign each occupied building to its best component by **production capacity** (today's rule, `UtilitySystem.ts:181-183`); per zone `deliveredTotal = min(zoneDemand, Σ available)`; apportion by largest remainder in integers (compare `demandᵢ × deliveredTotal mod zoneDemand`, ties by building id; leftover units one each); draw zone delivered from facilities in id order; `storageAfter = min(capacity, available − drawn)`, excess `spilled`. Conservation per facility: `storageBefore + production = drawn + storageAfter + spilled` — exact, asserted by the invariant.

**Snapshot write-back (live core):** `advanceWaterSupply(tick)` replaces `utilitySnapshot.water` with `{production: pass.productionUnits, demand: Σ demand over all occupied, served: pass.deliveredUnits, unserved: max(0, demand − served), serviceRatio: demand === 0 ? 1 : served / demand}` (mirroring `UtilitySystem.ts:162-176`) and merges per-building water ratios for occupied buildings, keeping power ratios from the snapshot the legacy tick just produced.

**Save:** new top-level `waterSupply: WaterSupplySnapshot`, always emitted (empty list when no water facility). Migration from `N`: hydrate through `hydrateCoreV<N>` (field stripped), then `waterSupply.restore` is skipped and records seed full for every placed water facility via the sync rule — migrated surplus cities continue tick-identically (Task 6 fixture).

## Determinism risks

- **Legacy overwrite ordering.** Inside one tick the legacy system recomputes `utilitySnapshot` at `%10`/`%50` (`LegacySimulationCoreBase.ts:795,925`) *before* the live `water-supply` system runs (`after: ['legacy-v7-city']`), so end-of-tick readers (HUD, Inspector, saves) see water-pass values. Consumers *inside* the legacy tick (the `%50` demand/attractiveness evaluation) see the previous pass — a one-pass lag, fully deterministic, and the same shape as `households.finance` running after the tick that feeds it. Do not try to fix this in 9.1 by editing the legacy loop (oracle risk); the lag is documented here and in `docs/ARCHITECTURE.md` (Task 9).
- **Checkpoint restore vs cache.** Restore rewinds roads/utilities revision numbers, but both cache keys are monotonic across restore (`RoadSystem.ts:21-22,82-83`; `UtilitySystem.ts:103`), so a stale cached index can never alias. Task 5's test must still prove storage/snapshot consistency after rollback.
- **Mid-run placement.** A facility placed between ticks syncs full at the next pass — a one-time bonus of ≤150 units vs the legacy model. Documented behaviour (spec Q6), pinned by test.
- **Float ratios.** Only `ratio`/`serviceRatio` are floats, both derived from integers at read time; apportionment itself is integer remainder arithmetic, so migrated float noise cannot change a delivery.
- **Ordering:** every iteration that can affect units is id-sorted (facilities, buildings, zones by component id). Component ids come from `buildRoadComponentIndex` assignment order (`UtilitySystem.ts:29-48`), which is a pure function of the roads list — deterministic, reused as-is.

## File Map

Modify (no creates):

- `src/data/utilities.ts` — `WATER_SUPPLY_RULES`.
- `src/simulation/utilities/UtilitySystem.ts` — `WaterSupplySystem`, pass/snapshot/restore types, `validateWaterSupply`.
- `src/simulation/core/SimulationCoreBase.ts` — `waterSupply` field + install, `advanceWaterSupply(tick)`, `waterSupplyFacilityAt(x, y)` getter, `water-supply-consistent` invariant registration.
- `src/simulation/core/SimulationCore.ts` — kernel system `water-supply` registration.
- `src/simulation/core/AuthoritativeTransactionCheckpoint.ts` — capture/restore `waterSupply`.
- `src/save/saveV9.ts` — `SaveV<N+1>`, serialize/hydrate, strip-on-migration.
- `src/save/save.ts` — chain to the new version.
- `src/ui/Inspector.ts` — facility card lines for water facilities.
- Tests: `tests/core-city-loop.test.ts`, `tests/save-v9.test.ts`, `tests/compound-mutation-rollback.test.ts`, `tests/presentation-contract.test.ts`, plus version-expectation bumps wherever `grep -rn "saveVersion, <N>\|0.<N>.0-" tests src` hits at implementation time (representative at base HEAD: `tests/save-v9.test.ts:262-270,336-337,372,426-427,457,1068,1096`, `tests/save-v8.test.ts:24-25`, `tests/phase1r-headless.test.ts:99-100`, `tests/smoke/phase6_smoke.py:120-121,155`, `tests/smoke/urban_fabric_smoke.py:133-134`).
- Docs: `README.md`, `docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md`, `docs/TESTING.md`, `docs/wiki/Current-Status-and-Roadmap.md`, `docs/wiki/Glossary.md`; `package.json` + the two version fields in `package-lock.json`.

---

### Task 1: Characterize today's water behaviour, add tuning constants

**Files:**
- Modify: `src/data/utilities.ts`
- Modify: `tests/core-city-loop.test.ts`

**Interfaces:**
- Produces: `WATER_SUPPLY_RULES = { passIntervalTicks: 10, storageCapacityPerFacility: 150 }`.

- [ ] **Step 1: Write the failing tests**

In `tests/core-city-loop.test.ts` beside the utility test at `:40-55` (same `flatTerrain`/`building` fixtures, same road row at `y:5`, utilities at `(3,6)`/`(6,6)`):

- Shortfall pin: place only `water` (capacity 150) and enough occupied buildings (use `definitionId`s of real variants via `building()` helper zones, or direct buildings with known `waterDemand`) that zone demand exceeds 150; assert every building's water ratio equals `UtilitySystem.evaluate`'s pro-rata value and `served + unserved === demand`.
- Orphan pin: `evaluate` after removing the road under the facility (rebuild roads without that cell) ⇒ water ratio 0, production 0.
- No-road-adjacent building ⇒ ratio 0.
- `WATER_SUPPLY_RULES` deep-equals `{ passIntervalTicks: 10, storageCapacityPerFacility: 150 }` and `UTILITY_DEFINITIONS.water.capacity === 150`.

- [ ] **Step 2: Verify RED**

```bash
node --experimental-strip-types --test tests/core-city-loop.test.ts
```

Expected: characterization assertions pass today (they pin current behaviour); the `WATER_SUPPLY_RULES` assertion fails (symbol missing).

- [ ] **Step 3: Implement**

Append `WATER_SUPPLY_RULES` to `src/data/utilities.ts` exactly as in Design decisions, `Object.freeze`d like the catalogue at `:10-14`. No other change.

- [ ] **Step 4: Verify GREEN** — same command; all tests in the file pass, characterization unchanged.

**Proves:** today's pro-rata/orphan semantics are pinned before any refactor, and the slice's only new tuning constants exist.

### Task 2: `WaterSupplySystem` pass, snapshot and restore (unit)

**Files:**
- Modify: `src/simulation/utilities/UtilitySystem.ts`
- Modify: `tests/core-city-loop.test.ts`

**Interfaces:**
- Consumes: `WATER_SUPPLY_RULES` (Task 1), `buildRoadComponentIndex` (`UtilitySystem.ts:25-59`), `UTILITY_DEFINITIONS` (`src/data/utilities.ts:12`), `definitionForBuilding`.
- Produces: `WaterSupplySystem` with `advance(tick, buildings): WaterSupplyPass`, `snapshot(): WaterSupplySnapshot`, `restore(snapshot, facilities): void`, `facilityView(facilityId): WaterFacilityPassRow | null` (last-pass row + current storage), `lastPass(): WaterSupplyPass | null`, `diagnostics(): Readonly<{passes: number; componentIndexBuilds: number; lastPassTick: number | null}>`; exported pure helper `apportionWaterUnits(entries: readonly Readonly<{ buildingId: string; demandUnits: number }>[], totalUnits: number): ReadonlyMap<string, number>` (validates safe-integer inputs, throws on fractional/negative demand or total above total demand); exported types from Design decisions.

- [ ] **Step 1: Write the failing tests**

Unit tests constructing `new WaterSupplySystem(roads, utilities)` on the Task-1 fixture (road row `y:5`, buildings above it, `water` at `(6,6)`):

- Surplus: demand < 150 ⇒ every ratio 1, delivered = demand, storage stays full, `spilled = production − demand` for the zone's facility.
- Deficit drains storage: demand > 150 with storage full ⇒ first pass delivers `min(demand, 150 + 150)`, ratios < 1 but > legacy pro-rata; second pass delivers `min(demand, 150 + storageLeft)`; eventually storage 0 and delivered = 150/pass steady state. Assert per-pass conservation `storageBefore + production = delivered + storageAfter + spilled` from the pass rows.
- Apportionment exactness: three buildings with demands (5, 14, 34) in a zone delivering 30 units ⇒ delivered sums to exactly 30, each ≤ demand, largest-remainder order respected (compute expected by hand in the test), ratios are `delivered/demand`.
- Multi-facility zone: two `water` facilities on one component draw in facility-id order (first facility's row shows storage drawn first).
- Orphan: facility whose adjacent road is removed ⇒ production 0, storage frozen (unchanged), buildings ratio 0.
- New facility syncs full; snapshot with a placed facility lists it at capacity before any pass.
- `snapshot()`/`restore()` round-trip; `restore` rejects (state byte-identical afterwards — snapshot before/after deep-equal): unknown facility id, duplicate id, fractional storage, negative storage, storage > capacity, non-array `facilities`.
- Cache: two `advance` calls with no road/facility change ⇒ `diagnostics().componentIndexBuilds` increases by exactly 1 total; after `roads.placePath` extends the road, next pass rebuilds exactly once more.
- Apportionment guard (direct `apportionWaterUnits` tests): fractional demand throws; negative demand throws; fractional total throws; total above Σdemand throws; empty entries with total 0 returns an empty map.

- [ ] **Step 2: Verify RED** — `WaterSupplySystem` missing; new tests fail to import/run.

- [ ] **Step 3: Implement**

In `UtilitySystem.ts` after `UtilitySystem` (end of file is fine):

- Storage map `Map<string, number>`; private `syncFacilities()` called at the start of `advance` and `snapshot`: prune ids not in current water facilities, seed new ids at `WATER_SUPPLY_RULES.storageCapacityPerFacility`.
- Component-index cache `{key: string, index}` keyed `` `${roads.geometryRevision}:${utilities.facilityRevision}` ``; rebuild via `buildRoadComponentIndex(this.roads)`; count builds in diagnostics.
- `apportionWaterUnits`: validate every `demandUnits` and `totalUnits` (`Number.isSafeInteger`, ≥ 0, total ≤ Σdemand) else throw; duplicate `buildingId` throws; floor shares + largest-remainder distribution in integers (compare `demandᵢ × totalUnits mod Σdemand`, ties by building id), one leftover unit each in remainder order.
- `advance`: collect water facilities sorted by id; per-facility zone via `index.adjacentComponent(x, y)` (`:54-56`); occupied buildings sorted by id, demand via `definitionForBuilding` (note: it falls back to the zone definition for unknown ids, `BuildingSystem.ts:29` — all catalogue demands are integers today, and `apportionWaterUnits` guards the boundary regardless); assignment via production capacity per component, tie lowest component id (mirror `:181-183`); zone totals; apportion via `apportionWaterUnits`; draw in facility-id order; update storage; build the `WaterSupplyPass`; store as `lastPassValue`; increment `passes`.
- `snapshot()`: sync, then sorted frozen `{facilities: [...]}`.
- `restore(snapshot, facilities)`: validate shape (record, array), then build a replacement map, checking each entry: id is a string naming a **water** facility in `facilities`, no duplicates, `storageUnits` safe integer within `[0, storageCapacityPerFacility]`; only then swap. Missing facilities in the snapshot are **not** an error here — `syncFacilities` seeds them full on next use (this is the migration path); the kernel invariant (Task 4) is stricter for live state.
- `facilityView(facilityId)`: merge last-pass row (or zeroes) with current storage; `null` for unknown/non-water id.
- `diagnostics()` as specified; counters are not part of `snapshot()`.

- [ ] **Step 4: Verify GREEN** — `tests/core-city-loop.test.ts` passes including Task 1 pins (legacy `evaluate` untouched).

**Proves:** the pass conserves integer units exactly, storage buffers deficits, orphans freeze, restore is atomic, and the topology cache rebuilds only on revision change.

### Task 3: Live-core wiring — field, kernel system, snapshot write-back

**Files:**
- Modify: `src/simulation/core/SimulationCoreBase.ts`
- Modify: `src/simulation/core/SimulationCore.ts`
- Modify: `tests/core-city-loop.test.ts`

**Interfaces:**
- Consumes: `WaterSupplySystem.advance/lastPass` (Task 2).
- Produces: `core.waterSupply` (readonly field on the live class in `SimulationCoreBase.ts`), `advanceWaterSupply(tick)` (public-ish core method beside `reconcileHouseholds` at `:1158-1161`), `waterSupplyFacilityAt(x, y)` getter (beside `signalTimingAt` at `:670-673`).

- [ ] **Step 1: Write the failing tests**

Beside the managed-core test at `tests/core-city-loop.test.ts:97-124` (reuse `buildManagedCore`):

- Managed city still saturates: after `step(1200)`, `utilitySnapshot.water.serviceRatio === 1` and power ratio 1 (existing assertions keep passing).
- Deficit city: build a core with one `water` facility and many occupied buildings (drive via zones + `step`, or restore a fabricated occupied set the way other live tests do — mirror the smallest existing pattern in this file); step past two 10-tick passes; assert `core.waterSupply.lastPass()` shows storage drained below capacity and `utilitySnapshot.water.served` equals the pass total (freshest-writer ordering), while a `LegacySimulationCore` twin with the same seed/terrain/inputs keeps legacy ratios (construct via the legacy import used by `tests/support/kernelParity.ts:72` pattern — check that helper before copying).
- Determinism: two live cores, same seed and inputs, `step(500)` ⇒ `serializeCore` deep-equal **except** none — full deep-equal (this also pre-pins Task 6's untouched-by-save state: `waterSupply` is not yet serialized, so deep-equal must hold without it).
- `waterSupplyFacilityAt` at the placed water cell returns the facility view; at a power facility cell and an empty cell returns `null`.

- [ ] **Step 2: Verify RED** — `core.waterSupply` undefined; kernel system absent.

- [ ] **Step 3: Implement**

- `SimulationCoreBase.ts`: import `WaterSupplySystem` (+ types) from `../utilities/UtilitySystem.ts`; declare `readonly waterSupply: WaterSupplySystem` near `households` (`:246`) with a `/** 9.1: ... */` comment; assign in the constructor after the 4R installs (`:321-339` area): `this.waterSupply = new WaterSupplySystem(this.roads, this.utilities);`
- `advanceWaterSupply(tick: number)`: `const pass = this.waterSupply.advance(tick, this.buildings.occupied());` then rebuild `this.utilitySnapshot` as in Design decisions (water resource from pass totals with demand over all occupied; per-building merge keeping existing `power`). Guard: skip the write if no pass change? No — always write; the legacy tick already replaced the object this tick.
- `waterSupplyFacilityAt(x, y)`: find facility at cell via `this.utilities.listFacilities()`, return `null` unless `type === 'water'`, else `this.waterSupply.facilityView(facility.id)`.
- `SimulationCore.ts`: in `registerUrbanFabricSystems()` after `households.life-cycle` (`:167-174`), register `{ id: 'water-supply', reads: ['legacy-v7-city'], writes: ['water-supply'], cadence: { every: WATER_SUPPLY_RULES.passIntervalTicks }, after: ['legacy-v7-city'], execute: ({ tick }) => this.advanceWaterSupply(tick) }`. Import `WATER_SUPPLY_RULES` from `../../data/utilities.ts`.

- [ ] **Step 4: Verify GREEN** — file passes; then `node --experimental-strip-types --test tests/save-v9.test.ts` still passes (no save change yet — `waterSupply` is live-only state at this point, exactly like the pre-save stage of earlier slices… note: any mid-slice commit must not claim save compat; Task 6 completes it before merge).

**Proves:** the live core runs the pass on cadence, HUD/gates see its ratios, the oracle is untouched, and twin cores stay deterministic.

### Task 4: Kernel invariant `water-supply-consistent`

**Files:**
- Modify: `src/simulation/utilities/UtilitySystem.ts` (export `validateWaterSupply`)
- Modify: `src/simulation/core/SimulationCoreBase.ts` (register invariant)
- Modify: `tests/core-city-loop.test.ts`

**Interfaces:**
- Consumes: `WaterSupplySnapshot`, `WaterSupplyPass` (Task 2), facility list.
- Produces: `validateWaterSupply(input: Readonly<{ facilities: readonly UtilityFacility[]; snapshot: WaterSupplySnapshot; lastPass: WaterSupplyPass | null }>): void` (throws on any §8-of-spec violation).

- [ ] **Step 1: Write the failing tests**

Pure-validator tests (assemble inputs by hand from a Task-2 fixture pass): unknown facility id throws `/missing/`-style; duplicate id; storage above capacity; fractional storage; placed water facility missing a record; pass totals not conserving (tamper `spilledUnits`); building delivered > demand; building with zone 0 but delivered > 0 (forge a pass row). Valid input passes. Live assertion: a stepped live core with a deficit city does not throw (implicit — invariant runs during `step`; make it explicit by stepping 500 ticks on the Task-3 fixture and asserting no throw + `serializeCore` works).

- [ ] **Step 2: Verify RED** — validator missing/ignored.

- [ ] **Step 3: Implement**

`validateWaterSupply` in `UtilitySystem.ts`: build the water-facility id set; check snapshot records exactly cover it (unknown/duplicate/missing each throw, naming the id); safe-integer + bounds per record; if `lastPass` present: per-facility conservation against snapshot storage for facilities in the pass (`storageAfter` in the row must equal the snapshot record), totals conservation (`production = delivered + Δstorage + spilled` summed from rows), per-building `0 ≤ delivered ≤ demand`, `Σ delivered = pass.deliveredUnits`. Registration in `SimulationCoreBase.ts` beside `civic-institutions-consistent` (`:442-465`): id `water-supply-consistent`, cadence `{ every: WATER_SUPPLY_RULES.passIntervalTicks }`, check assembles `{facilities: this.utilities.listFacilities(), snapshot: this.waterSupply.snapshot(), lastPass: this.waterSupply.lastPass()}`. Snapshot-first sync precedent: the civic check snapshots before validating (`:447-448`) — same here, so a just-placed facility gets its record before the completeness check.

- [ ] **Step 4: Verify GREEN** — focused file passes; `npm run typecheck` clean.

**Proves:** corrupt water state cannot exist undetected in a live core, and disconnected load (master invariant) is structurally impossible to represent.

### Task 5: Transaction checkpoint capture/restore

**Files:**
- Modify: `src/simulation/core/AuthoritativeTransactionCheckpoint.ts`
- Modify: `tests/compound-mutation-rollback.test.ts`

**Interfaces:**
- Consumes: `WaterSupplySystem.snapshot/restore` (Task 2), existing `utilities`/`utilitySnapshot` capture (`AuthoritativeTransactionCheckpoint.ts:24,28,107,111`).
- Produces: checkpoint field `waterSupply` captured/restored atomically with the rest.

- [ ] **Step 1: Write the failing tests**

Beside the signal-timing checkpoint test (`tests/compound-mutation-rollback.test.ts:116-146`): build a live core with a water facility and a deficit (step until storage < capacity), capture checkpoint, step until storage changes further (and `utilitySnapshot.water` changes), restore, assert `core.waterSupply.snapshot()` deep-equals the captured snapshot and `core.utilitySnapshot` deep-equals the captured one (`structuredClone` at capture, `:28`). Also assert the post-restore pass conserves (step 10 ticks, invariant quiet) — this pins the monotonic cache-key argument.

- [ ] **Step 2: Verify RED** — storage survives the rollback (not captured).

- [ ] **Step 3: Implement**

Capture: add `waterSupply: core.waterSupply.snapshot(),` beside `households: core.households.snapshot()` (`:83`). Restore: after `core.utilities.restore(...)` (`:107`) and the `utilitySnapshot` assignment (`:111`), add `core.waterSupply.restore(checkpoint.waterSupply, core.utilities.listFacilities());`. Diagnostics counters are **not** captured (non-persisted, spec §5.3).

- [ ] **Step 4: Verify GREEN** — rollback file passes; run `tests/core-city-loop.test.ts` again.

**Proves:** a failed tick rolls storage and ratios back together, with no stale topology cache.

### Task 6: Save version `N+1` — serialize, hydrate, migrate, corrupt

**Files:**
- Modify: `src/save/saveV9.ts`, `src/save/save.ts`
- Modify: `tests/save-v9.test.ts`; version bumps per File Map grep; `package.json` + two `package-lock.json` version fields.

**Interfaces:**
- Consumes: `WaterSupplySnapshot` (Task 2), facility list restored by the inner hydrate (`saveLegacy.ts:178`).
- Produces: `SaveV<N+1>` with `waterSupply: WaterSupplySnapshot`, `serializeCoreV<N+1>`, `hydrateCoreV<N+1>`; `serializeCore`/`hydrateCore` end at `N+1`; game version `0.<N+1>.0-water-supply`.

- [ ] **Step 1: Write the failing tests** (in `tests/save-v9.test.ts`, beside the V24 block at `:419-650`)

- Round-trip: live core with a drained facility (storage < capacity, reached by stepping a deficit fixture) ⇒ `serializeCore` carries `waterSupply.facilities` with that exact storage; `hydrateCore(structuredClone(save))` restores it; re-serialize deep-equals.
- Empty city: no water facility ⇒ `waterSupply.facilities` deep-equals `[]` (field present).
- Continuation: save at tick T, step original and restored 400 ticks, serializations deep-equal (pattern `:436-439`).
- Migration: take a current save, relabel `saveVersion`/game version to `N` and delete `waterSupply` ⇒ hydrate succeeds, every placed water facility's storage is full, and — on a **surplus** fixture — 400-tick continuation equals the uninterrupted core (pattern `:448-470`). Add the stripped-field variant: an `N`-labelled payload still carrying a forged `waterSupply` hydrates with full storage (field stripped, V24 precedent `saveV9.ts:1706-1727`), including a forged fractional-storage payload (ignored, never honoured).
- Corruption (clone a V<N+1> save, mutate, `assert.throws` + `assertCorruptRejected` atomicity pattern at `:593-650`): unknown facility id; duplicate facility id; non-water facility id; fractional storage; negative storage; storage above `storageCapacityPerFacility`; `facilities` not an array; entry not an object; wrong game version (`/invalid V<N+1> game version/`).

- [ ] **Step 2: Verify RED** — new version absent; `saveVersion` assertions at `tests/save-v9.test.ts:262-270` etc. will be updated as part of this task, not before.

- [ ] **Step 3: Implement**

- `saveV9.ts` (append after V24 at `:1689-1735`): `SaveV<N+1> = Omit<SaveV<N>, "saveVersion" | "gameVersion"> & Readonly<{ saveVersion: N+1; gameVersion: "0.<N+1>.0-water-supply"; waterSupply: WaterSupplySnapshot }>` (import the type); `serializeCoreV<N+1>(core, base = serializeCoreV<N>(core))` spreading base then overriding envelope + `waterSupply: core.waterSupply.snapshot()` (mirror V21 at `:1026-1036`); `hydrateCoreV<N+1>`: wrong version ⇒ `hydrateCoreV<N>(stripWaterSupplyForMigration(input))` (strip helper mirroring `:1707-1716`); right version but wrong `gameVersion` ⇒ throw; else strip envelope to `N`, delegate, then `core.waterSupply.restore(snapshot.waterSupply, core.utilities.listFacilities())` — restore's own validation throws whole for forged payloads (the candidate core is discarded, nothing committed to the caller).
- `save.ts`: import/export `SaveV<N+1>`, `serializeCoreV<N+1>`, `hydrateCoreV<N+1>`; `serializeCore` return type and outermost wrap (`:62-67`), `hydrateCore` delegate (`:69`).
- Bump `package.json` to `0.<N+1>.0-water-supply` and the two `package-lock.json` fields by hand (`grep -n '"version"' package-lock.json` at implementation time). Update every version-expectation assertion and Python smoke found by the File Map grep.

- [ ] **Step 4: Verify GREEN** — `tests/save-v9.test.ts` and every touched version-expectation file pass.

**Proves:** storage persists, round-trips and continues identically; pre-slice saves migrate to full storage with identical surplus continuation; forged payloads are rejected whole.

### Task 7: UI read-only — facility Inspector shows water state

**Files:**
- Modify: `src/ui/Inspector.ts`
- Modify: `tests/presentation-contract.test.ts`

**Interfaces:**
- Consumes: `SimulationCore.waterSupplyFacilityAt(x, y)` (Task 3).
- Produces: presentation-only lines; no writes anywhere.

- [ ] **Step 1: Write the failing tests**

Beside the inspector tests at `tests/presentation-contract.test.ts:51-65` (fixture `managedCore()` places water at `(9,8)`, `:29`): `inspectCell(core, 9, 8)` is `kind: 'utility'` with lines matching `/storage/i`, `/production/i`, `/delivered/i` and concrete numbers (storage `150` on the surplus fixture); the power facility cell `(4, 8)` shows no storage line; inspection mutates nothing (`serializeCore` deep-equal before/after, pattern from the signal-timing inspector test at `:67+`).

- [ ] **Step 2: Verify RED** — lines absent (facility card is id + static sentence, `Inspector.ts:407-413`).

- [ ] **Step 3: Implement**

In the utility branch (`Inspector.ts:407-414`): after the existing lines, if `facility.type === 'water'`, read `core.waterSupplyFacilityAt(x, y)` and append e.g. `` `Storage: <storageUnits> / 150 units` ``, `` `Production: <productionUnits> units/pass · Delivered: <deliveredUnits> · Spilled: <spilledUnits>` ``, `` `Zone demand: <zoneDemandUnits> units · Zone delivered: <zoneDeliveredUnits> units` `` (units from the view; storage capacity from `WATER_SUPPLY_RULES`). No `ToolController`/`GameApp` changes.

- [ ] **Step 4: Verify GREEN** — presentation tests pass; `npm run architecture:check` passes.

**Proves:** players can see why water service is what it is, with zero presentation-side authority.

### Task 8: Performance budget (deterministic work counts)

**Files:**
- Modify: `tests/core-city-loop.test.ts` (budget test)
- Modify: `tests/kernel-performance-evidence.md`, `docs/TESTING.md`

**Interfaces:**
- Consumes: `WaterSupplySystem.diagnostics()` (Task 2).
- Produces: recorded budget; no production change expected.

- [ ] **Step 1: Write the failing tests**

Scale fixture in `tests/core-city-loop.test.ts`: flat terrain (reuse/extend the `flatTerrain` helper pattern at `:14-17`, e.g. 100×100), one paved road row per building row, `W` occupied buildings and `F` water facilities; run `advance` (via a live core `step` or direct system calls — direct `WaterSupplySystem` calls keep setup off the budget) for `P` passes with no topology change, then one road extension, then `P` more passes. Assert: `componentIndexBuilds === 2` total (initial + after extension) regardless of `P` (use two different `P` values, e.g. 10 and 100, fresh systems); `passes === P` each run; delivered totals equal the closed-form expectation for the fixture (steady-state surplus ⇒ all demand met). Snapshot cost: `snapshot()` between passes does not increase `componentIndexBuilds`.

- [ ] **Step 2: Verify RED** — if Task 2's cache is correct this may pass immediately; that is acceptable — record it as a regression pin, smash the cache key in a scratch run to confirm the test *can* fail, then restore. (Do not commit the smashed version.)

- [ ] **Step 3: Implement**

No production change unless the test exposes a rebuild leak — fix the key/caching in `UtilitySystem.ts`, never the assertion. Record measured counts + informational timings (three isolated runs, per evidence-file house style at `tests/kernel-performance-evidence.md:127`) in a new "Phase 9.1 — Water Supply performance budget" section; add the contract bullet to `docs/TESTING.md` near the other performance budgets (`:119-121`).

- [ ] **Step 4: Verify GREEN** — budget test passes repeatably.

**Proves:** steady-state water cost is `O(buildings + facilities)` per pass with zero topology rebuilds, budgeted without wall-clock assertions (`docs/TESTING.md:121`).

### Task 9: Docs + final gate

**Files:**
- Modify: `README.md`, `docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md`, `docs/TESTING.md`, `docs/wiki/Current-Status-and-Roadmap.md`, `docs/wiki/Glossary.md`

- [ ] **Step 1:** Version mentions: `README.md:41`, `docs/ARCHITECTURE.md:240-245` (head envelope block), `docs/SAVE_FORMAT.md:1-8` (new head section `## Water supply V<N+1> additions` modelled on `:10-34`), `docs/TESTING.md:377`, `docs/wiki/Glossary.md:79` (new `Save V<N+1>` entry + `Water supply` term if used).
- [ ] **Step 2:** `docs/ARCHITECTURE.md`: add a Save V<N+1> section in the style of `:187-257` (owner `WaterSupplySystem` in `UtilitySystem.ts`, live-only, tick order after `legacy-v7-city`, invariant `water-supply-consistent`, checkpoint coverage, the one-pass-lag note from Determinism risks), and a Phase 9 authority paragraph near the utility-relevant sections.
- [ ] **Step 3:** `docs/SAVE_FORMAT.md`: `waterSupply` shape, sorted-by-facility-id rule, storage bounds validation, migration ("missing field ⇒ storage full; surplus continuation identical; forged field on old envelope stripped").
- [ ] **Step 4:** `docs/wiki/Current-Status-and-Roadmap.md`: under the new Phase 9 heading (added by the design branch), mark 9.1 implemented with its save version and known gaps (Q3 pipes, Q5 yield, Q7 demand drivers). `docs/TESTING.md`: add the new contracts (conservation/apportionment, cache budget, migration identity, corruption set) near `:185-200`.
- [ ] **Step 5: Verify**

```bash
npm run format
npm run verify:fast
```

Expected: all green. If `verify:full` can run (Chromium available), run it too and record the result; otherwise state it was not run.

**Proves:** docs match shipped behaviour and the full gate is green.

## Test list (consolidated)

| Kind | Where | Cases |
|---|---|---|
| Characterization | `tests/core-city-loop.test.ts` | Today's pro-rata shortfall, orphan facility, unconnected building (Task 1). |
| Unit | `tests/core-city-loop.test.ts` | Surplus/deficit storage drain, conservation identity per pass, largest-remainder apportionment exactness, multi-facility draw order, orphan freeze, snapshot/restore atomic rejection, cache-build counts (Task 2). |
| Live | `tests/core-city-loop.test.ts` | Managed city still saturates; deficit city drains + ratios; legacy twin unchanged; twin-core determinism; `waterSupplyFacilityAt` nulls (Task 3). |
| Invariant | `tests/core-city-loop.test.ts` | Each corrupt shape throws; live core passes after stepping (Task 4). |
| Checkpoint rollback | `tests/compound-mutation-rollback.test.ts` | Storage + snapshot restored exactly; post-restore pass conserves (Task 5). |
| Save round-trip | `tests/save-v9.test.ts` | Drained storage persists and re-serializes deep-equal; empty-city field present (Task 6). |
| Save continuation | `tests/save-v9.test.ts` | Save at T ⇒ 400-tick continuation identical (Task 6). |
| Migration | `tests/save-v9.test.ts` | `N` save ⇒ full storage, surplus continuation identical; forged field on `N` envelope stripped/ignored (Task 6). |
| Corruption | `tests/save-v9.test.ts` | Unknown/duplicate/non-water facility, fractional/negative/over-capacity storage, non-array, non-object entry, wrong game version ⇒ whole-load rejection (Task 6). |
| UI read-only | `tests/presentation-contract.test.ts` | Facility lines show storage/production/delivered; power cell unaffected; inspection mutates nothing (Task 7). |
| Performance | `tests/core-city-loop.test.ts` + `tests/kernel-performance-evidence.md` | `componentIndexBuilds` exact counts independent of pass count; closed-form delivered totals (Task 8). |

## Acceptance

9.1 is done when Tasks 1–9 have landed, `npm run verify:fast` is green, and
the evidence shows (a) the legacy oracle byte-identical (twin-core test +
unchanged legacy assertions), (b) conservation-exact integer water service
with storage buffering through the pass, the invariant, the checkpoint
and the save, (c) pre-9.1 saves migrating with identical surplus
continuation, and (d) the player-visible facility state read-only in the
Inspector. Open spec questions Q3 (pipes), Q4 (rationing), Q5 (yield),
Q7 (demand drivers), Q8 (tariffs) and Q9 (condition/failures) remain
deferred exactly as the spec records them.
