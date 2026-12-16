# Phase 9 — Metropolitan Infrastructure Networks Design

## Status

Design proposal, docs only. Written 2026-12-15 against `origin/main` HEAD
`36de2a9fd80a9d3e08a47ce56956ba2edddcc789` on branch
`docs/phase9-spec-and-plan`. No production code or tests are changed by this
document. The first-slice implementation plan is
`docs/superpowers/plans/2026-12-15-phase9-1-water-supply.md`.
Slice 9.1 (water supply) was subsequently implemented and ships as Save V26
(`0.26.0-water-supply`, migrating from V25), and slice 9.2 (wastewater) was
subsequently implemented and ships as Save V27 (`0.27.0-wastewater`,
migrating from V26); slices 9.3–9.5 remain design only.

Sources, all verified against the base HEAD:

- Master design: `docs/superpowers/specs/2026-08-24-civic-foundry-2.0-master-design.md`
  — non-negotiable invariants `:44-60`, Phase 1R hydrology `:335-345`,
  Phase 4R `:548-597`, demand drivers in 6R `:642-718` and 7R `:720-834`,
  Phase 9 `:858-877`, Phase 10 `:879-883`, Phase 11 `:885-889`,
  network registry `:1030-1032`, derived-state policy `:1034-1047`,
  save-version strategy `:1049-1062`, compatibility-facade strategy
  `:1064-1076`, invariant test list `:1098-1116`.
- Authority map: `docs/ARCHITECTURE.md` — `WorldFoundation` `:29-40`,
  current save version `:240-245`, live kernel scheduling `:149-163`.
- Roadmap: `docs/wiki/Current-Status-and-Roadmap.md` — at base HEAD Phase 9
  appears only in the long-range sequence (`:146`, after this branch's pointer edit); the
  phase completion gate is at `:162-164`.
- Code evidence is cited inline as `path:line` throughout §2 and §5–§8.

At writing time the current save version is **V24**
(`src/save/save.ts:62-69`: `serializeCore` ends at `serializeCoreV24`,
`hydrateCore` delegates to `hydrateCoreV24`; `gameVersion`
`0.24.0-signal-timing` at `docs/ARCHITECTURE.md:243-244`). The next free
version is therefore V25 **at writing time**; every slice in this spec must
read the then-current version from `serializeCore` at implementation time
and ship `N+1`. Do not hard-code 25.

## 1. What the master design requires

Phase 9 (`master-design.md:858-877`) asks for explicit utility and major
infrastructure graphs, one typed network per utility:

```text
Electricity:       generation → transmission → substation → distribution → load
Water:             source → treatment → storage → pumping → distribution
Wastewater:        collection → pumping → treatment → discharge/reuse
Drainage:          catchment → inlet → pipe/channel → detention/outfall
Telecommunications: backbone → exchange/node → local coverage
```

Plus one cross-network sentence (`:877`): *"Infrastructure owns capacity,
condition, maintenance, failures and upgrade state."*

Solid waste is **not** a Phase 9 chain in the master design. It is 4R.5
(`:586-588`: generation, collection, transfer, recycling, landfill and
treatment as linked logistics), and its authority already exists (see §2).
Whether Phase 9 deepens solid waste into an infrastructure graph, or leaves
it wholly with 4R, is open question Q2 (§12). This spec therefore scopes
five network slices (§3) and treats solid waste as a boundary decision, not
an invented sixth slice.

The master invariants that bind every Phase 9 slice
(`master-design.md:44-60`):

- **Determinism** (`:46`): same seed + same authoritative state + same
  ordered commands ⇒ same future. No `Math.random`, no wall-clock, no
  `Object.keys`-order iteration over saved/user data (AGENTS.md rule 1).
- **One authoritative owner per domain** (`:47`); derived views never own.
- **Explicit conservation** (`:49`): water, money, load delivered/unserved
  reconcile exactly (see the integer rules in §6).
- **No teleporting network effects** (`:51`): outcomes require actual
  connectivity and capacity. The invariant test list makes this concrete:
  *"utility load cannot receive capacity from disconnected assets"*
  (`:1116`).
- **Inspectable causality** (`:50`): every served/unserved number must be
  explainable from named facilities, zones and demands.
- **Save compatibility is deliberate** (`:53`) and **no fabricated history**
  (`:54`): each slice ships one new save version with a migration (§7).
- **Tiered fidelity** (`:52`, `:62-105`): buildings/zones are Tier A
  entities; household/firm demand is Tier B weighted cohorts; regional
  imports/exports are Tier C aggregates, promoted only at the boundary.

## 2. Current state (evidence at base HEAD)

Phase 9 replaces a *transitional* utility model, it does not start from
nothing. The roadmap lists utilities among the transitional gameplay
domains (`Current-Status-and-Roadmap.md:39-41`).

### 2.1 The existing utility model

| Fact | Evidence |
|---|---|
| Three placeable facility types only: `power`, `water`, `landfill`, each with one lumped `capacity` | `src/data/utilities.ts:1-14` (`power` capacity 180, `water` 150, `landfill` 90) |
| Placement requires buildable terrain, a road-adjacent cell, no occupant, and treasury funds | `UtilitySystem.placeFacility`, `src/simulation/utilities/UtilitySystem.ts:77-88` |
| Service is computed per **road component**: facility capacities are summed into the road component adjacent to the facility; a building joins the adjacent component with the most capacity (`bestComponent`, tie by component id) | `UtilitySystem.ts:109-142`, `:181-183`; components from `buildRoadComponentIndex` `:25-59` |
| Shortfall rationing is **pro-rata**: every building in a component gets the same ratio `min(1, capacity / componentDemand)`; no allocation, no storage, no flow, no condition, no failures | `UtilitySystem.ts:152-157` |
| Buildings with no adjacent component get ratio 0; a facility whose road was demolished contributes 0 | `:113-117`, `:152-153` |
| Snapshot is floats: `{production, demand, served, unserved, serviceRatio}` per resource plus `perBuilding` ratios | `:10-15`, `:162-179` |
| Demand per occupied legacy building is a static integer per building variant (`waterDemand` 5–50, `powerDemand` 6–90), resolved through `definitionForBuilding` | `src/data/buildings.ts:5-27`, `:33-121`; `src/simulation/buildings/BuildingSystem.ts:28`, `:110-111` |
| Canonical `BuildingV2` demand exists but is **not** what utilities consume: area-based `waterDemand`/`powerDemand` per 1,000 m² | `src/simulation/buildings/BuildingMetrics.ts:67-68`; `src/data/buildingTypologies.ts:54-55` |
| Utility ratios feed development gates, city demand, attractiveness and population | `src/simulation/development/DevelopmentFeasibilitySystem.ts:235,360` (`minimumUtilityRatio`, from `src/data/buildings.ts:23`); `LegacySimulationCoreBase.ts:952-968` (demand), `:987-1011` (attractiveness, water < 0.5 caps it), `:820-831` (service demand, `utilityByBuilding`) |
| Facility operating cost is charged to the treasury in the legacy economy settle; construction cost is debited at placement | `LegacySimulationCoreBase.ts:970-978`; `UtilitySystem.ts:84,94-96` |
| Evaluation cadence inside the legacy tick: every 10 ticks (service loop) and again every 50 ticks (core city loop) | `LegacySimulationCoreBase.ts:786-795`, `:790`, `:923-925` |
| Facilities persist in the legacy save envelope (`utilities.facilities` + `nextId`) and in the transaction checkpoint | `src/save/saveLegacy.ts:40,129,178,250`; `AuthoritativeTransactionCheckpoint.ts:24,107` |
| Player tools exist: Power plant (`P`), Water works (`W`), Landfill (`G`), group "Utilities" | `src/app/GameApp.ts:92-94,108-110`; placement via `src/ui/ToolController.ts:73-75` → `core.placeUtility` (`LegacySimulationCoreBase.ts:420-434`) |
| HUD meters and Inspector already read `utilitySnapshot` | `src/ui/Hud.ts:68-69`; `src/ui/Inspector.ts:220,364-365,407-413`; renderer tracks `core.utilities.facilityRevision` (`src/rendering/gpu/GpuWorldRenderer.ts:733,762`) |

### 2.2 What does not exist yet

Verified by repo-wide search at base HEAD: there is **no** sewer,
wastewater, stormwater-pipe, electricity-grid, or telecom code under
`src/` (search hits for `pipe` are `pipeline`/`PlanningPipeline` false
positives), and no explicit pipe/line asset anywhere. Specifically absent:

- explicit edges/nodes for any utility (connectivity today is *derived
  from roads at evaluation time*, never stored);
- sources distinguished from treatment/storage/pumping (one `water`
  facility conflates the whole master chain);
- storage levels, line losses, pressure/head, pipe capacity;
- wastewater collection/treatment/discharge and return flows;
- drainage assets (detention, inlets, outfalls) — hydrology exists (below)
  but no asset layer consumes it for drainage;
- generation/transmission/substation stages for power (the `power`
  facility is the same lumped model as water);
- telecom backbone/exchange/coverage of any kind;
- condition, maintenance backlog, failure/outage state, or upgrade state
  on utility facilities (master `:877` requirements);
- a live-only replacement system: `UtilitySystem` is shared by the frozen
  legacy oracle and the live core alike
  (`LegacySimulationCoreBase.ts:281` constructs it; the live core inherits
  it), so Phase 9 authority must be introduced live-core-only behind the
  existing compatibility seam (master `:1064-1076`), exactly as 4R/6R/7R/8
  did (e.g. `CivicInstitutionSystem` installed only in the live core,
  `SimulationCoreBase.ts:321-322`; `FirmAccountsSystem` via
  `setAccountsPolicy`, `SimulationCoreBase.ts:342-343`).

### 2.3 Adjacent authorities Phase 9 must read, not duplicate

- **WorldFoundation (1R)** owns terrain, groundwater, hydrology, watersheds
  (`docs/ARCHITECTURE.md:29-40`). Read APIs: `terrainSampleAt(x, y)` returns
  physical + hydro sample (`src/world/foundation/WorldFoundation.ts:62-65`);
  the sample carries `groundwaterDepthMeters` and `surfaceWater`
  (`src/world/terrain/TerrainTypes.ts:14,18`); `HydrologyModel.sampleAt`
  (`src/world/hydrology/HydrologyModel.ts:71-75`) gives `watershedId`,
  `flowAccumulation`, `floodSusceptibility`
  (`src/world/hydrology/HydrologyTypes.ts:11`); watersheds/channels are
  enumerable (`HydrologyModel.ts:76-77`); `runDesignStorm` exists
  (`WorldFoundation.ts:72`) with an impervious-surface seam
  `FloodExternalSurface.imperviousFractionAt`
  (`HydrologyTypes.ts:19`). Ordinary ticks do not mutate terrain/hydrology
  (`docs/ARCHITECTURE.md:175-177`).
- **Civic institutions (4R)** own service facilities, staffing, condition,
  and the waste logistics chain: `CivicInstitutionSystem` is installed
  live-only (`SimulationCoreBase.ts:321-339`), waste depots/recycling run
  through `WasteCollectionSystem.setLogisticsPolicy`
  (`src/simulation/services/WasteCollectionSystem.ts:41-44`, wired at
  `SimulationCoreBase.ts:324-328`), landfill volume is a 4R constant
  (`src/simulation/services/ServiceFacilitySystem.ts:329`). The legacy
  `landfill` *utility facility* is a separate transitional artefact that
  also feeds the legacy garbage evaluation
  (`LegacySimulationCoreBase.ts:926-936`).
- **Economy (6R)** already posts firm utility costs to a ledger with a
  `utilities` account (`src/data/economy.ts:103`: `LEDGER_ACCOUNTS`
  includes `'utilities'`), in integer cents
  (`src/simulation/economy/EconomyScheduler.ts:162-168`), including a
  utility-cost penalty that grows as utility ratio falls (`:117`,
  `utilityPerJob` at `src/data/economy.ts:21`). Sectors carry
  `energyIntensity` (`src/data/economy.ts:68`), not yet consumed as a
  physical load.
- **Households (8)** settle income less living and housing costs only —
  there is no household water/power charge today
  (`src/simulation/population/PopulationSystem.ts:340-358`). Any household
  utility bill is new demand-side state, not a rewire of existing plumbing.
- **Real estate (7R)** gates development on `minimumUtilityRatio`
  (above); pro-forma operating expenses are the enquiry surface where
  utility *cost* would become visible to developers. Phase 9 must not
  change 7R gate semantics silently: a ratio is a ratio (§5.4).

## 3. Slice split

One slice per network chain stage-set, each landed the way recent slices
landed (AGENTS.md "How a feature slice lands"; `civic-foundry-slice`
skill): owning-system change behind the live-core seam, kernel invariant,
checkpoint capture, one new save version with migration, read-only UI,
docs, acceptance evidence. Order below is the **recommended** order;
water first is the premise of the companion plan and is flagged for
product-owner confirmation as Q1. Rationale: wastewater and stormwater
both consume water-system outputs, 1R hydrology is already authoritative
and tested, and power shares the road-component seam so it can follow the
pattern water establishes.

| Slice | Master chain | New owning system (existing file only, AGENTS.md rule 11) | Consumes (read-only) | Produces (authoritative) |
|---|---|---|---|---|
| **9.1 Water supply** | source → treatment → storage → pumping → distribution | `WaterSupplySystem` folded into `src/simulation/utilities/UtilitySystem.ts`, live core only | placed `water` facilities (`UtilitySystem`), roads (`RoadSystem`), occupied buildings + `waterDemand` definitions | per-facility storage + production, per-zone delivered/unserved in integer units, per-building water ratio feeding the existing `utilitySnapshot.water` |
| **9.2 Wastewater** | collection → pumping → treatment → discharge/reuse | `WastewaterSystem` folded into `UtilitySystem.ts` | 9.1 delivered volumes (the only legal inflow basis), buildings served | collected/treated/discharged volumes per zone, untreated fraction (input to Phase 10) |
| **9.3 Stormwater / drainage** | catchment → inlet → pipe/channel → detention/outfall | drainage system folded into `UtilitySystem.ts`; reads `WorldFoundation` hydrology | 1R watersheds/channels/flood susceptibility, impervious surface from roads/buildings, design-storm results | per-catchment detained volume, outfall flow, flood-depth modifier inputs for Phase 10 |
| **9.4 Electricity** | generation → transmission → substation → distribution → load | `PowerSystem` folded into `UtilitySystem.ts` | `power` facilities, buildings/`powerDemand`, sector `energyIntensity` (later) | per-zone generated/delivered/unserved load, per-building power ratio |
| **9.5 Telecommunications** | backbone → exchange/node → local coverage | `TelecomSystem` folded into `UtilitySystem.ts` | buildings/parcels as coverage endpoints | coverage state per building/zone (demand-side only in first tranche) |
| **9.6 Solid waste (conditional)** | 4R.5 chain (master `:586-588`) | **no new owner proposed** — stays with `CivicInstitutionSystem` + `WasteCollectionSystem` unless Q2 decides otherwise | — | — (see Q2) |

Non-goals for the whole phase: climate forcing (Phase 10, master `:881`),
fund accounting/tariff policy beyond existing treasury charges (Phase 11,
`:887`), megaproject construction sequencing (Phase 14, `:907`), regional
imports/exports (Phase 15, `:913`) — each is a boundary in §10, not a
Phase 9 deliverable. The frozen V7 oracle (`LegacySimulationCore`) keeps
today's lumped model for every slice; the legacy path is removed only
after a network's replacement is accepted (master `:15` invariant, strategy
`:1076`).

### 3.1 The first slice (9.1) in one paragraph

9.1 replaces the *water half* of `UtilitySystem.evaluate` in the **live
core only** with an explicit, conserved, integer-unit pass: each placed
water facility is a source/treatment/storage/pumping node with production
from the existing catalogue capacity (150/pass) and a bounded storage
level; distribution zones are today's road components (pipes implicit in
the road corridor — see Q3); demand is today's per-building `waterDemand`;
shortfall is apportioned pro-rata in integer units (§5.4) so gameplay
ratios are unchanged in shape; the pass runs on the existing 10-tick
utility cadence and writes the existing `utilitySnapshot.water` and
per-building ratios, so every current consumer (HUD, Inspector,
development gates, attractiveness) works unchanged. The companion plan
(`2026-12-15-phase9-1-water-supply.md`) details the tasks.
§§4–11 below specify the phase-wide rules each slice must follow; §5.5
and §8 state the 9.1 specifics.

## 4. Authority map

One owner per piece of state (master `:47`; AGENTS.md rule 2). "Reads"
never writes another system's stores; cross-domain writes go through the
owning system's typed API (the `setXPolicy` install pattern is the
precedent: `SimulationCoreBase.ts:321-363`).

| State | Owner | Phase 9 relationship |
|---|---|---|
| Terrain, groundwater, watersheds, channels, flood susceptibility, design-storm result | `WorldFoundation` (`docs/ARCHITECTURE.md:29-40`) | Read-only input (source siting/yield later, catchment for 9.3). Phase 9 never mutates it. |
| Legal parcels, frontage, access | `CadastralGraph` (`ARCHITECTURE.md:42-52`) | Read-only in 9.1 (buildings already carry demand inputs); parcel-linkage of facilities is a later question (Q13). |
| Roads and road geometry revisions | `RoadSystem` / 3R runtime | Read-only: road components and their `geometryRevision` (`src/world/roads/RoadSystem.ts:19-22,63-64,73-74,82-83`) are the caching key for derived zone topology. Road authority is unchanged (`ARCHITECTURE.md:181-185`). |
| Placed utility facilities (existence, cell, type, ids) | `UtilitySystem` (`UtilitySystem.ts:61-107`) | Phase 9 systems **read** the facility list; they own only their per-facility operational state keyed by facility id. Placement/removal semantics stay transitional until Q13 is decided. |
| Water operational state (storage, per-pass flows, diagnostics) | `WaterSupplySystem` (9.1, new, live-only) | Owns storage levels and the pass computation; writes the water half of `utilitySnapshot` through the live core (§5.5). |
| Wastewater / stormwater / power / telecom operational state | respective Phase 9 systems (§3) | Same pattern: own operational state, read facilities/buildings/world, publish ratios/volumes. |
| Buildings and their definitions (`waterDemand`, `powerDemand`, ratios) | `BuildingSystem` + `src/data/buildings.ts` | Read-only demand input in 9.1; `BuildingV2` area-based demand is a later, separately-decided switch (Q7). |
| Households, people, household money | `HouseholdRegistry` (8.x) | Read-only for future demand traits; no write-back in 9.1. |
| Firm accounts and the economic ledger (incl. `utilities` account) | `FirmAccountsSystem` (`EconomyScheduler.ts:162-168`) | 9.1 posts nothing new; future tariffs/water charges post here in integer cents (§6.3). Treasury operating-cost charging is unchanged in 9.1. |
| Treasury cash | `TreasurySystem` | Unchanged in 9.1 (construction debit at placement, operating cost in legacy settle). |
| Service facilities, staffing, waste logistics (4R.5) | `CivicInstitutionSystem` / `WasteCollectionSystem` | Untouched by 9.1. Solid-waste boundary is Q2. |
| The frozen V7 oracle's utility outcomes | `LegacySimulationCore` | Untouched by every slice: no shared-code behaviour change may leak into `UtilitySystem.evaluate`'s legacy path. |

Composition rules for implementers: new live systems are constructed and
wired in `SimulationCoreBase.ts` beside the other live-only systems
(`:226-249`, `:321-363`), advance as kernel systems after
`legacy-v7-city` (precedent: `households.registry` at
`src/simulation/core/SimulationCore.ts:151-158`), and register invariants
beside the civic/3R invariants (`SimulationCoreBase.ts:429-477`).

## 5. Data model

### 5.1 Common shape (all networks)

Each network is three things, kept distinct:

1. **Assets** — placed facilities, owned today by `UtilitySystem`
   (`UtilityFacility {id, type, x, y}`, `UtilitySystem.ts:9`). Phase 9
   slices may add asset *types* only by extending `UtilityFacilityType`
   and `UTILITY_DEFINITIONS` (`src/data/utilities.ts:1-14`) with their own
   save version; 9.1 adds none.
2. **Topology** — derived, never persisted (master derived-state policy
   `:1034-1047`): nodes are facilities; zones are road components
   (`buildRoadComponentIndex`, `UtilitySystem.ts:25-59`); edges are the
   implicit facility↔zone and building↔zone adjacencies that exist today
   (`:113-142`). Explicit pipe/line edges, when a later slice introduces
   them (Q3), become assets with their own ids; topology derivations are
   then rebuilt from assets + roads on load, exactly as the 3R network is
   rebuilt from persisted roads (`docs/ARCHITECTURE.md:261`).
3. **Operational state** — the only new persisted state per slice:
   per-facility integer levels (storage), plus the snapshot needed to
   re-derive ratios. Everything else (ratios, per-building delivered
   amounts, zone totals) is recomputed by the pass and exposed through
   snapshots, following the `snapshot()`/`restore()` validate-before-commit
   pattern (archetype: `FirmAccountsSystem.restore`,
   `EconomyScheduler.ts:375-401`).

### 5.2 Units

- Water/wastewater/stormwater volumes and electricity load are
  **integer units** in the demand-unit scale already used by
  `BuildingDefinition.waterDemand`/`powerDemand`
  (`src/data/buildings.ts:12-13`). No litres/kWh conversion layer exists
  today and 9.1 does not invent one; if a later slice wants physical
  units it must say so via Q5/Q7 answers and a tuning table in
  `src/data/utilities.ts`.
- Money is **integer cents** wherever it moves (§6.3). Catalogue costs in
  `src/data/utilities.ts:5-8` are whole currency units today and are
  debited as such (`UtilitySystem.ts:84`); 9.1 changes no prices.

### 5.3 Snapshot shapes (sketch, per slice)

```ts
// 9.1 — persisted (Save N+1) and checkpointed:
WaterSupplySnapshot = Readonly<{
  facilities: readonly Readonly<{ facilityId: string; storageUnits: number }>[];
  // sorted by facilityId; storageUnits is a safe integer, 0 <= v <= storageCapacity
}>;

// 9.1 — transient pass output (not persisted; ratios ride utilitySnapshot):
WaterSupplyPass = Readonly<{
  perBuilding: Readonly<Record<string, Readonly<{ demandUnits: number; deliveredUnits: number; ratio: number }>>>;
  facilities: readonly Readonly<{ facilityId: string; productionUnits: number; deliveredUnits: number; spilledUnits: number; storageUnits: number }>;
  totals: Readonly<{ productionUnits: number; deliveredUnits: number; unservedUnits: number; spilledUnits: number }>;
}>;
```

Later slices follow the same split: small persisted level-state +
transient pass output. Diagnostics (pass counts, index-build counts) are
non-persisted, following the `urbanFabricLive` precedent
(`src/simulation/core/SimulationCore.ts:88-91`).

### 5.4 Allocation semantics

Today's pro-rata float ratio (`UtilitySystem.ts:152-153`) is the gameplay
contract the development gates read (`minimumUtilityRatio`). 9.1 keeps
pro-rata *shape* but makes it conservation-exact in integers:

- Zone delivered total `D' = min(zoneDemand, zoneAvailable)` in integer
  units, where `zoneAvailable = Σ (productionᵢ + storageᵢ)` over the
  zone's facilities.
- `D'` is apportioned to buildings by largest remainder (floor shares,
  then one unit each to the largest fractional remainders, ties broken by
  building id in ordinal order), so `Σ delivered = D'` **exactly** and no
  building is delivered more than its demand.
- Per-building `ratio = delivered / demand` (demand 0 ⇒ ratio 1, matching
  `UtilitySystem.ts:153`) remains a derived float view; ratios are never
  persisted as authority (the legacy `cached.utilities` copy in old saves
  is compatibility state, `src/save/saveLegacy.ts:45,183`).

Priority rationing (hospitals first, etc.) is explicitly **not** 9.1
semantics; it is Q4.

### 5.5 The 9.1 pass (normative for the companion plan)

Cadence: every 10 ticks (the existing utility cadence,
`LegacySimulationCoreBase.ts:786-795`), as a live kernel system after
`legacy-v7-city` (kernel due-rule: `src/simulation/kernel/KernelTypes.ts:22-25`).
Per pass, for each water facility (sorted by facility id):

1. `production = UTILITY_DEFINITIONS.water.capacity` (150) if the facility
   is adjacent to a road component, else 0 (orphaned facilities freeze;
   mirrors `UtilitySystem.ts:113-117`).
2. `available = storageBefore + production`.
3. Zone demand and building assignment use today's rules unchanged
   (adjacent-component candidacy, `bestComponent` by production capacity,
   tie by component id — `UtilitySystem.ts:131-141,181-183`) so the slice
   changes *supply accounting*, not *who may connect*.
4. Deliver `D'` per §5.4; draw from facilities in facility-id order.
5. `storageAfter = min(storageCapacity, available − drawn)`;
   the excess over the cap is `spilled` (counted, discarded).
   Conservation per facility per pass, exact in integers:
   `storageBefore + production = drawn + storageAfter + spilled`.

Storage capacity starts as a tuning constant next to the catalogue
(`src/data/utilities.ts`), proposed 150 units (one pass of production);
tuning sign-off is Q6. Power and landfill halves of `UtilitySystem` are
untouched in 9.1.

## 6. Determinism and integer rules

### 6.1 Determinism

- AGENTS.md rule 1 applies verbatim: stable sorted iteration everywhere
  (by facility id, building id — `localeCompare`/ordinal, never
  `Object.keys` order over loaded data; precedent
  `UtilitySystem.ts:49-51`, `EconomyScheduler.ts:367`); kernel RNG streams
  only, no `Math.random`, no wall-clock. 9.1 draws **no** random numbers
  (storage/apportionment are pure functions of state), so save→load→continue
  equivalence does not depend on RNG state; failure modelling in later
  slices must name its stream in its spec (master `:58` invariant 13).
- The pass is a pure function of (facilities, roads, occupied buildings,
  prior storage, tick). Same inputs ⇒ same outputs, in any chunking of
  `step()` calls (the standing Urban Fabric requirement,
  `docs/ARCHITECTURE.md:161`).

### 6.2 Integer units (flows)

- All persisted flow/level values are safe integers, validated with
  `Number.isSafeInteger` at every restore/hydration boundary (precedent
  `EconomyScheduler.ts:376-379`); fractional or unsafe values throw,
  never clamp or normalize silently (precedent: signal-timing validation,
  `docs/SAVE_FORMAT.md:33`).
- Apportionment arithmetic uses integer remainders (compare
  `demandᵢ × D'` remainders modulo zone demand), not float shares, so
  float noise in migrated state cannot change a delivery
  (`docs/ARCHITECTURE.md:249` is the standing example of this hazard).

### 6.3 Integer cents (money)

- Where a slice moves money (future tariffs, water charges posted to the
  ledger's `utilities` account), amounts are integer cents internally and
  dollars only at presentation boundaries, exactly as firm accounts do
  (`EconomyScheduler.ts:162-168,350-363`): every material transfer is a
  balanced double-entry move, the ledger sums to zero, and the invariant
  throws rather than tolerating drift. 9.1 moves no new money: facility
  construction still debits the treasury (`UtilitySystem.ts:84`) and
  operating cost still settles in the legacy economy pass
  (`LegacySimulationCoreBase.ts:974`). Any 9.1-adjacent price change
  requires its own PO decision (Q8) and cents conversion at the boundary.

## 7. Save and migration strategy

One new save version **per slice** (AGENTS.md rule 4; master `:1053-1062`).
Template: the V21/V24 chain in `src/save/saveV9.ts` — `SaveV<N+1>` as
`Omit<SaveV<N>, "saveVersion" | "gameVersion">` plus the new field,
`serializeCoreV<N+1>(core, base)`, `hydrateCoreV<N+1>` delegating older
input through `hydrateCoreV<N>` (`saveV9.ts:1019-1057` for a field-adding
version, `:1689-1735` for the strip-and-delegate migration precedent);
`src/save/save.ts:62-69` is rewired to end at the new version.

Per-slice rules:

- **Validate before commit.** Hydration builds and validates the complete
  candidate state first (facility references against the *restored*
  facility list, safe-integer bounds, duplicate ids); a forged payload
  throws whole and leaves no partial state (AGENTS.md rule 4; pattern
  `saveV9.ts:1042-1057`). Unknown/duplicate facility ids throw naming the
  id — they are corruption, not stale bookkeeping to prune (contrast the
  pruned `lastSteppedTicks` precedent in transport saves).
- **Migration preserves facts, initializes new state transparently**
  (master `:1057-1061`). For 9.1: placed water facilities are existing
  authoritative facts (persisted since legacy saves,
  `src/save/saveLegacy.ts:178`); storage is genuinely new state,
  initialized to **full** (`storageCapacity`) at migration so a migrated
  surplus city continues at today's ratios tick-for-tick, and a migrated
  deficit city gains one documented buffer discharge, not fabricated
  history (master `:54`). The continuation test must use a surplus-city
  fixture so migrated ≡ uninterrupted (Q6 covers the tuning sign-off).
- **Pre-version fields are stripped, not honoured**, on old envelopes
  (V24 precedent, `saveV9.ts:1706-1727`): a `waterSupply` field forged
  onto an `N`-labelled payload changes nothing.
- **Round-trip, corruption, continuation tests** are mandatory per slice
  (patterns: `tests/save-v9.test.ts:419-439` round-trip+continuation,
  `:448-470` migration identity, `:593-650` corruption set with
  `assertCorruptRejected` atomicity). Version-expectation sites are
  bumped by grep at implementation time (`saveVersion, <N>` /
  `0.<N>.0-` in `tests/`, plus the Python smokes
  `tests/smoke/phase6_smoke.py:120-121,155`,
  `tests/smoke/urban_fabric_smoke.py:133-134` at base HEAD), and
  `package.json`/`package-lock.json` version fields are set by hand
  (AGENTS.md slice checklist). The snapshot field is always emitted in
  the new version (empty `facilities: []` when none placed) — unlike V24
  omit-at-default there is no default-city byte-identity requirement,
  because the envelope version itself changes.

## 8. Kernel invariants

Each slice registers one pure validator (precedents:
`validateCivicInstitutions` registered at `SimulationCoreBase.ts:442-465`;
`validateTransportation3R` at `:429-441`), assembled from public snapshots
so the check itself cannot rebuild topology or perturb state. For 9.1,
`validateWaterSupply` throws when:

- a storage record references an unknown or duplicate facility id, or a
  placed water facility has no record;
- any `storageUnits` is negative, fractional, unsafe, or above the
  storage capacity;
- the last pass totals do not conserve:
  `production = delivered + Δstorage + spilled` per facility and in total;
- any building's delivered exceeds its demand, or a building with no
  supplying zone shows delivered > 0 (master `:1116`: no capacity from
  disconnected assets);
- `Σ delivered` over buildings disagrees with the zone totals.

Cadence: every pass (10 ticks) for 9.1 — cheap because it re-reads the
pass output rather than re-deriving topology (see §9). Later slices add
their own validators the same way (wastewater: collected ≤ delivered
inflow; stormwater: detained + discharged ≤ inflow; power: the §5.4
conservation law). The legacy oracle registers none of them.

Transaction checkpoint: every slice adds its snapshot to
`captureAuthoritativeTransactionCheckpoint` /
`restoreAuthoritativeTransactionCheckpoint`
(`AuthoritativeTransactionCheckpoint.ts:74-84` capture side,
`:123-156` restore side are the recent-slice precedents), so a failed tick
rolls the network back with the rest of the city
(`docs/ARCHITECTURE.md:161,255`). Note the existing `utilities` +
`utilitySnapshot` capture (`:24,28,107,111`) is necessary but not
sufficient: storage levels are new authority and must be captured
alongside, in the same freeze.

## 9. Performance budget approach

House rules (standing, `docs/TESTING.md:119-121`): deterministic
work-count budgets, **no wall-clock assertions**, measured values recorded
in `tests/kernel-performance-evidence.md` (3R at `:58-83`, 4R at
`:98-123`, 7R at `:136-171` are the templates).

For Phase 9 the budget shape is fixed per slice:

- **Pass cost** is `O(roads + buildings + facilities)` per pass. Today
  `UtilitySystem.evaluate` rebuilds the road-component index on every
  call (`UtilitySystem.ts:110`) — called at both the 10- and 50-tick
  legacy evaluations. 9.1 caches the index in `WaterSupplySystem` keyed
  by `(roads.geometryRevision, utilities.facilityRevision)` (both
  monotonic across restores: `RoadSystem.ts:21-22,82-83`;
  `UtilitySystem.ts:67-69,85,103`), so steady-state passes rebuild zero
  times. Diagnostic counters (`passes`, `componentIndexBuilds`) make this
  assertable through the public API without production instrumentation
  beyond the counters themselves (non-persisted, §5.3).
- **Snapshot/restore/checkpoint cost** is `O(facilities)` with zero
  topology rebuilds (4R precedent: checkpoint capture computes no derived
  views, `tests/kernel-performance-evidence.md:119`).
- **Scale scenario**: a flat paved grid at the 3R evidence scale
  (10,000 road cells, `tests/kernel-performance-evidence.md:60`) plus
  occupied buildings on each frontage; assert exact rebuild counts and
  ceilings expressed as functions of roads/buildings/facilities. Timings
  are recorded informationally only.
- A budget failure is fixed by fixing the algorithm/cache, never by
  weakening a functional assertion (`docs/TESTING.md:121`).

## 10. Demand, causality and finance integration

Demand drivers, in the order slices should wire them (each step is a
decision, not a silent swap — Q7):

1. **9.1:** legacy `BuildingDefinition.waterDemand` per occupied building
   (parity with today, `UtilitySystem.ts:128-130`). This is the only
   driver in 9.1.
2. **Later:** `BuildingV2` area-based demand
   (`BuildingMetrics.ts:67-68`) when canonical buildings become the
   demand authority for utilities; household-weighted demand from
   Phase 8 cohorts (people per building via housing allocations,
   `SimulationCoreBase.ts:1158-1160` pattern); firm demand from filled
   jobs × sector energy/water intensity (`src/data/economy.ts:21,68` —
   read-only until a slice owns it); civic-facility consumption
   (hospitals/schools are service facilities today and consume nothing
   in `UtilitySystem`).
   Double-counting guard: a building's demand has exactly one source at
   any time; switching sources is a save-versioned behaviour change with
   its own migration test.
3. **Wastewater (9.2)** inflow is 9.1's *delivered* volume times a return
   fraction (Q10) — never demand, never production. Untreated discharge
   is an output to Phase 10, not a Phase 9 effect.
4. **Stormwater (9.3)** inflow is 1R runoff over catchments; the
   impervious seam already exists (`HydrologyTypes.ts:19`). Climate
   forcing stays Phase 10 (`master:881`).
5. **Electricity (9.4)** mirrors 9.1 with `powerDemand`; sector
   `energyIntensity` joins only when firm load becomes authoritative
   (Q12), since firms today pay a *penalty price*, not a physical load
   (`EconomyScheduler.ts:117`).

Finance boundaries: construction debits and treasury operating costs stay
as today in 9.1. Tariffs, household/firm water bills and any
`utilities`-ledger posting pattern are Phase 11 territory (master `:887`)
unless the product owner pulls a minimal bill into a network slice (Q8);
if pulled in, it posts in integer cents through `FirmAccountsSystem`'s
ledger (§6.3) and the household analogue in Phase 8's settlement
(`PopulationSystem.ts:340-358`).

## 11. UI surfaces

Presentation reads state and emits typed commands only (master `:48`;
`docs/ARCHITECTURE.md:284-298`). Per slice, in order:

1. **Read-only first** (9.1): HUD water meter already mirrors
   `utilitySnapshot.water.serviceRatio` (`Hud.ts:68-69`) and needs no
   change; the building Inspector line already shows water % (`Inspector.ts:365`).
   The 9.1 addition is the *facility* Inspector: today a utility facility
   shows only its id and a static operating-cost sentence
   (`Inspector.ts:407-413`). 9.1 adds production/storage/delivered/zone
   demand lines read through a typed core getter (precedent:
   `signalTimingAt`, `SimulationCoreBase.ts:670-673`).
2. **Overlays later:** a water-service analytical overlay (zone/storage
   tint) is presentation work in the renderer, mutually exclusive with
   other analytical modes per `ARCHITECTURE.md:298`; it is **not** in 9.1.
3. **Placement/editing later:** the Water works tool (`GameApp.ts:93`,
   `ToolController.ts:73-75`) needs no change in 9.1 because 9.1 adds no
   asset types. New tools (tanks, pipes, substations, exchanges) arrive
   with their slices and only through typed core commands; the UI never
   validates or stores network state itself (3R signal-timing editor is
   the precedent, `docs/ARCHITECTURE.md:265`).

## 12. Testing and acceptance

Per slice (consolidated; the 9.1 plan expands this into tasks):

- **Characterization first:** pin today's behaviour that must survive
  (component assignment, pro-rata shape, orphan facilities) before
  refactoring, following the signal-timing plan's Task 1 pattern.
- **Unit:** pass arithmetic (conservation, apportionment order, storage
  fill/drain/spill, multi-facility zones, orphan freeze), snapshot/restore
  atomic rejection.
- **Live:** twin seeded cores produce deep-equal saves; a deficit city
  visibly drains storage then rationing; `LegacySimulationCore` output is
  byte-identical to before the slice.
- **Invariant:** each §8 corrupt shape throws; live core passes after
  long steps.
- **Checkpoint:** capture → mutate → rollback restores storage, snapshot
  ratios and diagnostics consistently (pattern
  `tests/compound-mutation-rollback.test.ts:116-146`).
- **Save:** round-trip deep-equal, 400-tick continuation identity,
  previous-version migration identity, corruption set (unknown/duplicate
  facility, fractional/negative/over-capacity storage, wrong game
  version) rejected whole with a pre-existing core untouched
  (`tests/save-v9.test.ts:593-650` pattern).
- **Performance:** §9 work-count budget recorded in
  `tests/kernel-performance-evidence.md`.
- **UI read-only:** Inspector lines derive from typed getters; inspection
  mutates nothing (serialize before/after deep-equal).
- **Gate:** `npm run verify:fast` green; `verify:full` when Chromium is
  available, otherwise stated as not run. Phase acceptance additionally
  requires the roadmap's phase gate
  (`Current-Status-and-Roadmap.md:162-164`: design, plan, tests,
  typecheck/lint/build, invariants, save/load/replay, migration fixtures,
  performance budget, smoke tests, docs).

## 13. Open questions for the product owner

These are decisions the spec deliberately does **not** make. Q1–Q4 block
or shape the 9.1 plan's first tasks; the rest gate their own slices.

**Product-owner decisions recorded 2026-12-15** (for 9.1 unless noted):

- **Q1:** Water first — confirmed.
- **Q2:** Solid waste stays wholly in 4R.5; no Phase 9 solid-waste slice.
- **Q3:** No placeable pipes in 9.1; distribution is implicit in road corridors.
- **Q4:** Keep pro-rata rationing, conservation-exact in integers (§5.4).
- **Q5:** 9.1 uses fixed catalogue source capacity; terrain-derived yield is later.
- **Q6:** Storage is 150 units per facility; migrated/placed facilities start full.
- **Q7:** Keep legacy `waterDemand` as the 9.1 demand driver.
- **Q8:** No tariffs or water bills in 9.1.
- **Q14:** Deferred (no regional boundary flows before Phase 15).
- Q9–Q13 remain open for their own slices.

**Save-version reservation:** V25 is reserved by the curb-regulation branch
(`feature/3r-curb-regulation-controls`, in progress). Phase 9.1 therefore
ships **Save V26** (`0.26.0-water-supply`) and must not merge before V25.
Its save tasks land last, migrating from V25, so a V25 shape change only
adjusts the save layer.

- **Q1 — Slice order.** The master lists electricity first (`:862-863`);
  this spec/plan lead with water (wastewater/stormwater depend on it; 1R
  hydrology is ready). Confirm water-first, or reorder?
- **Q2 — Solid waste.** Master Phase 9 has no waste chain; 4R.5 owns waste
  logistics today. Should any Phase 9 slice deepen solid waste (e.g. a
  transfer/landfill infrastructure graph), or does it stay wholly 4R?
  Recommendation in this spec: stays 4R; the legacy `landfill` utility
  facility is retired only under a named later slice.
- **Q3 — Pipes as assets.** 9.1 proposes implicit distribution along road
  corridors (today's component model). When/if do explicit placeable
  pipes/lines arrive, with what placement tool, cost, and bulldoze
  semantics? (Note: no utility-removal path exists in the live bulldoze
  override today, whose kinds are road/building/zone —
  `SimulationCoreBase.ts:512-536`.)
- **Q4 — Shortage rationing.** 9.1 keeps pro-rata (today's shape,
  §5.4). Any priority order (residential before industrial? civic
  facilities first?) in a later slice?
- **Q5 — Source yield.** Fixed catalogue capacity (9.1 proposal) vs
  terrain-derived yield from groundwater depth/surface water/watershed
  (1R samples exist, §2.3)? If derived: which formula, and does siting a
  water works on a river/lake cell change its capacity?
- **Q6 — Storage tuning.** 150 units/facility (one pass of production)
  and migrated facilities starting full (§7): sign off, or pick other
  numbers?
- **Q7 — Demand authority switch.** When do `BuildingV2` area-based
  demands, household cohorts, firm jobs and civic facilities replace (or
  join) legacy `waterDemand`? One building, one demand source at a time
  (§10) — which source per slice?
- **Q8 — Tariffs and bills.** Do households/firms pay for water in Phase 9
  (integer-cents ledger postings), or does charging wait for Phase 11
  municipal finance? 9.1 assumes waiting.
- **Q9 — Condition, maintenance, failures, staffing.** Master `:877`
  requires infrastructure to own these eventually. Which slice adds
  condition wear, which adds failures (deterministic RNG stream choice),
  and do water works get 4R-style staffing?
- **Q10 — Wastewater return fraction.** What share of delivered water
  returns as wastewater, and is treatment capacity per-facility (9.2
  design) or zoned? Discharge/reuse effects belong to Phase 10 — confirm
  the boundary.
- **Q11 — Stormwater assets vs design storms.** Are detention/inlet assets
  player-placed in 9.3, and how do they modify `runDesignStorm` output
  vs ordinary-tick drainage? Climate scenarios stay Phase 10 — confirm.
- **Q12 — Power/telecom scope.** For 9.4/9.5: which demand drivers and
  placement tools are in the first tranche of each, and is telecom
  coverage a development gate (like `minimumUtilityRatio`) or advisory?
- **Q13 — Facility lifecycle.** Bulldoze/removal of utility facilities,
  stranded storage on road demolition, and parcel-linkage of facilities
  (cadastre) are undefined today. Decide before any slice needs removal.
- **Q14 — Regional boundary flows.** External purchase/sale of water or
  power (Tier C, master `:93-105`) is Phase 15 in the master sequence.
  Confirm no slice before then may import/export across the boundary.

## Appendix — evidence map for the 9.1 plan

| Spec claim | Verified at |
|---|---|
| Lumped facilities, pro-rata rationing, component model | `UtilitySystem.ts:25-59,77-88,109-183`; `src/data/utilities.ts:10-14` |
| Demand definitions and consumers of ratios | `src/data/buildings.ts:5-27,33-121`; `LegacySimulationCoreBase.ts:786-795,820-831,923-925,952-1011`; `DevelopmentFeasibilitySystem.ts:235,360` |
| Live-only installation precedent | `SimulationCoreBase.ts:226-249,321-363,429-477`; `SimulationCore.ts:75-79,113-185` |
| Kernel cadence | `KernelTypes.ts:22-25`; `SystemScheduler.ts:154-157` |
| Checkpoint pattern | `AuthoritativeTransactionCheckpoint.ts:24,28,74-84,107,111,123-156` |
| Save chain + V21/V24 templates | `save.ts:62-69`; `saveV9.ts:1019-1057,1689-1735`; `saveLegacy.ts:40,129,178,250` |
| 1R read APIs | `WorldFoundation.ts:62-72`; `HydrologyModel.ts:71-77`; `HydrologyTypes.ts:11,19-23`; `TerrainTypes.ts:14,18,24` |
| 4R waste boundary | `WasteCollectionSystem.ts:41-44`; `ServiceFacilitySystem.ts:329`; `SimulationCoreBase.ts:324-328` |
| Integer-cents ledger precedent | `EconomyScheduler.ts:162-168,350-401`; `src/data/economy.ts:21,103` |
| Performance budgets | `docs/TESTING.md:119-121`; `tests/kernel-performance-evidence.md:58-171` |
| UI read surfaces | `Hud.ts:68-69`; `Inspector.ts:220,364-365,407-413`; `GameApp.ts:92-94,184`; `ToolController.ts:73-75` |
| Test patterns | `tests/core-city-loop.test.ts:40-55,111-124`; `tests/save-v9.test.ts:262-270,419-470,593-650`; `tests/compound-mutation-rollback.test.ts:116-146`; `tests/presentation-contract.test.ts:22-49` |
