# Prism Engine: a gated native migration program

Status: proposal, 2026-12-15; status updated 2026-12-22. This document does not transfer authority.

**Update, 2026-12-22.** Rust is now the chosen direction for new Prism work. The
[flood trial](2026-12-22-prism-rust-flood-trial-design.md) is the approved next
step and replaces "Next stack: world shadow" below as the starting point. The
authority gates, domain order and reference projections here still apply. The
C++ mirror stays until the trial is accepted. Since this document was written,
C++ mirrors of all 11 reference projections landed on `main`. They re-encode and
hash TypeScript snapshots and calculate no gameplay.

## Present boundary

Prism is the program for evolving the existing runtime through measured,
domain-by-domain migration, not an authoritative runtime object. Today the
accepted runtime is `SimulationKernel`, `SimulationCore`, the domain owners,
and the read-only `GpuWorldRenderer` (`docs/wiki/Runtime-Architecture.md:13`,
`docs/wiki/Runtime-Architecture.md:44`, `docs/wiki/Runtime-Architecture.md:66`).
The kernel owns orchestration and deterministic infrastructure; world and
cadastre have distinct TypeScript owners (`docs/cpp/MIGRATION_BASELINE.md:10`).
The renderer does not create simulation or save facts
(`docs/ENGINEERING_STANDARDS.md:71`). The desktop GPU ADR keeps that boundary
(`docs/adr/0002-desktop-gpu-runtime.md:17`).

The concrete substrate is C++ Stack 0: its ABI and Node bridge exchange
commands, steps, snapshots, events, hashes and a normalized V9 copy
(`docs/cpp/NATIVE_ENGINE.md:29`, `docs/cpp/NATIVE_ENGINE.md:35`). The shadow
session is opt-in (`src/native/ShadowSimulationRunner.ts:70`,
`docs/cpp/NATIVE_ENGINE.md:51`). Stack 0 is isolated and transitional; the
registry calls its kernel native-authoritative, while all gameplay domains
remain TypeScript-authoritative and native-unowned
(`docs/cpp/NATIVE_AUTHORITY_STATE.json:3`, `docs/cpp/NATIVE_ENGINE.md:5`,
`docs/cpp/NATIVE_ENGINE.md:59`). This kernel registry entry describes the
native migration substrate, not a replacement for the live TypeScript kernel.
The Stack 7 inventory is historical, including its Prism branch classification
(`docs/repository/STACK_7_HEALTH_BASELINE.md:73`); branch names are not proof of merged
runtime behavior.

## Authority transfer

Use the existing C006 state machine, one step at a time: TypeScript authority,
shadow, parity accepted, native authority, then TypeScript removal. Shadow never
commits accepted gameplay facts; rollback from an experimental shadow means
disabling it and retaining the TypeScript path. The registry is monotonic, so
an accepted-state reversal needs an explicit reviewed recovery procedure,
not an undocumented backwards edit (`docs/cpp/NATIVE_AUTHORITY_GATES.md:9`).

Gate A requires native implementation and focused tests without accepted native
mutation. Gate B requires C005 evidence, accepted classification,
deterministic repeats, invariants, persisted continuation, and stack budget.
Gate C additionally requires native ownership, a single native command path,
disabled TypeScript mutation and integration/continuation tests. Gate D requires
no remaining runtime dependency on the old implementation, native replacement
tests, ledger/count checks and a build (`docs/cpp/NATIVE_AUTHORITY_GATES.md:54`).
Use `cpp:parity:evidence:verify`, `cpp:authority:verify`,
`cpp:ts-ledger:verify`, and `cpp:ts-count:guard`; these complement focused
native and integration tests and do not substitute for human review
(`package.json:19`, `docs/cpp/NATIVE_AUTHORITY_GATES.md:122`). The ledger
tracks files; its status alone cannot prove behavioral parity
(`docs/cpp/TS_REWRITE_LEDGER.json:3`, `docs/cpp/PARITY_EVIDENCE_SCHEMA.md:169`).

## Proposed order

These are sequencing hypotheses, not promises of transfer dates. Each domain
must independently clear the existing gates; split a domain further if its
dependencies or evidence demand it.

1. **World:** terrain, geography and hydrology provide the physical substrate;
   bounded snapshots and seeded fixtures make initial comparison measurable.
2. **Cadastre:** legal geometry and lineage depend on stable physical context;
   topology, precision and mutation history raise the risk.
3. **Buildings:** parcel references and lifecycle depend on cadastre; compare
   normalized building state and references before considering cutover.
4. **Transportation:** network topology and movement depend on physical and
   built context; routing and tick-order differences need wider scenarios.
5. **Population:** housing and movement connect buildings and transport; identity
   and conservation increase continuation risk.
6. **Economy:** firms, labor and freight couple population and transport; compare
   inventories and flows, not aggregate totals alone.
7. **Services:** facilities, staffing, dispatch and vehicles couple the preceding
   systems and therefore have the broadest integration surface.

The current ownership inventory and existing corpus supporting this ordering
are in `docs/cpp/MIGRATION_BASELINE.md:14` and
`docs/cpp/MIGRATION_BASELINE.md:40`; exact dependencies and sequence must be
revalidated against current code at each stack boundary.

## Next stack: world shadow

Scope is a native, read-only semantic mirror of `WorldFoundation`: terrain,
geography, hydrology and flood state. Start with deterministic initial-state
snapshots, then add state transitions and events before claiming domain-wide
parity. Do not claim cadastre, rendering, or gameplay ownership. TypeScript
remains the accepted owner (`docs/cpp/MIGRATION_BASELINE.md:16`).

First harden the existing C005 validator against parity records that label
different recorded values as matches. This is control-plane work, not a world
implementation or evidence of world parity. Follow with representative empty,
generated, water/flood and saved-world fixtures, including boundary and invalid
inputs; compare normalized world snapshots, drained events, versioned semantic
hashes and invariants at multiple ticks. Repeat both runtimes from the same
seed, input and command journal. Preserve mismatches and classify them; only
`PARITY` or an accepted, regression-backed `CORRECTION` can reach Gate B
(`docs/cpp/PARITY_EVIDENCE_SCHEMA.md:8`,
`docs/cpp/NATIVE_AUTHORITY_GATES.md:69`). Passing the validator checks the
artifact contract, not the truth or provenance of its measurements.

The TypeScript reference now projects the public authoritative world snapshot to
sorted, detached JSON and hashes its canonical UTF-8 JSON using the existing
version 2 FNV-1a 64-bit domain hash convention. It also returns a hash of
each top-level snapshot value (including terrain, geography, hydrology,
lastFloodResult, legacyCompatibility and metadata), using the same algorithm. The reference fixtures cover a
minimal legacy world, generated world, flood and V9 reload. Spatial indexes and
render data are excluded; cell arrays retain cell-index order and geography,
watershed and channel records are sorted by ID. These are reference-side results.
The C++ mirror reproduces their encoding and hashes but does not calculate world
state, so it is not evidence of world parity. Do not emit a C005 world evidence
skeleton, placeholder native values, or parity claims. Produce C005 world
evidence only after native code calculates world state.

**Proposed, pending maintainer confirmation:** compare canonical values exactly,
without epsilon comparisons. Reject non-finite numbers; normalize negative zero
and encode continuous values as scaled integers, as follows:

| Field family | Decimal places | Resolution basis |
| --- | ---: | --- |
| Slope, aspect and geography coordinates | 8 | Terrain slope and aspect are generated to 8 decimals; geometry uses the same proposed precision. |
| Soil, bedrock and groundwater depths; bearing capacity; legacy elevation | 5 | Terrain generation and legacy terrain use 5 decimals. |
| Other continuous world values, including elevation, hydrology, flood volumes and depth | 6 | Terrain elevation, hydrology susceptibility and channel capacity use 6 decimals; flood and other continuous fields use the same proposed precision. |
| Dimensions, seed, cell indexes, counts and other integer fields | Exact | Integer values are preserved. |

For each continuous field, multiply its binary64 value by binary64 10^p, with
round-to-nearest, ties-to-even multiplication, then reject non-finite results or
scaled magnitudes greater than 2^53. Take floor(abs(scaled)); increment it if
the remaining fraction is at least 0.5, then apply the original sign. This rounds
half away from zero, and either sign of zero becomes integer 0. The C++ mirror
must use IEEE-754 binary64 arithmetic without excess precision or fast-math and
must check the scaled bound before converting the rounded result to int64_t;
2^53 is exactly representable and fits int64_t. Integer fields are checked as
integers, kept unscaled, and subject to the same magnitude bound. They are
width, height, seed, outletIndex, memberCount, upstreamAreaCells, fromIndex,
toIndex, receiver, flowAccumulation and accumulation. JSON numbers are emitted
as decimal integers; object keys follow JavaScript UTF-16 sort order, arrays
retain their specified order, and JSON string escaping must match JSON.stringify.
The hash is FNV-1a over the UTF-8 bytes of that JSON, starting at
14695981039346656037, multiplying by 1099511628211 modulo 2^64 after each XOR.
Each section hash covers only the JSON value of its named top-level key. Version
1 has no consumers beyond the replaced reference tests and fixtures.

The last two rows extend generator precision to values that may have finer
intermediate resolution; their suitability for cross-runtime parity needs
maintainer review. The existing native ownership status remains unowned.
Persistence: `serializeCore` in `src/save/save.ts` defines the current save version; the
native boundary explicitly remains a normalized V9 copy
(`src/native/NativeEngineBridge.ts:176`, `docs/cpp/NATIVE_ENGINE.md:55`). Do
not present it as a current save or use it for player saves. V9 fixtures can support
shadow experiments only within their represented state; domain acceptance for
current gameplay requires a separately reviewed boundary for the current save and
round-trip, corruption, migration and continuation evidence. No save version
changes in this first slice.

Determinism budget: zero differences in canonical semantic output or repeat
runs, with sorted stable identifiers, defined numeric behavior and no wall
clock or unseeded randomness. Never hash object memory or unordered iteration
(`docs/cpp/PARITY_EVIDENCE_SCHEMA.md:190`). Performance budget: establish
paired TS/native baselines on fixed representative small and large scenarios,
record hardware, build, warmup, sample count, median and p95 step time and peak
memory. Before Gate B the maintainer must approve numeric ceilings and show no
regression against them; no existing numeric budget is assumed here
(`docs/ENGINEERING_STANDARDS.md:92`, `docs/cpp/NATIVE_AUTHORITY_GATES.md:78`).
Keep profiling diagnostic and outside authoritative results.

Rollback before cutover is to disable the opt-in shadow, retain fixtures and
diagnostics, and leave TypeScript and player saves untouched. A future cutover
must ship a rehearsed recovery path for the single owner and current saves,
including checkpoint restoration and continuation checks, before Gate C.

Open decisions: confirmation of world projection coverage and numeric precision; current-save
boundary design; representative scenarios and approved performance ceilings;
the reviewed recovery procedure after an accepted authority transition.

### Cadastre reference projection v1

The TypeScript reference projects the current cadastral snapshot: nodes, edges
(including rights-of-way), blocks, parcels, easements and lineage. Stable IDs
order entities and unordered references. Parcel boundary edges remain topology;
the traced outer ring is an additional geometric projection. The derived lot
facade and caches are excluded. The current model has exactly one outer ring per
parcel and no interior rings. Adding interior rings is a model change and must
increment the cadastre projection version. Rings omit a repeated closing point,
use counterclockwise orientation according to the signed area of quantized
vertices, and begin at the lexicographically smallest vertex. Fewer than three
distinct vertices and zero quantized area are rejected. Easement polylines retain
vertex order. Lineage is authoritative, so split followed by assembly is not a
hash reset even if the resulting physical footprint matches.

| Field | Decimal places | Rationale |
| --- | ---: | --- |
| Coordinates (nodes, rings, centroids, easements) | 6 | One micrometre grid, finer than the geometry system's centimetre grid. |
| Parcel area in square metres | 6 | At most 0.0000005 m² rounding per value, 100,000 times smaller than the 0.05 m² conservation tolerance. |
| Lineage ticks | integer | Discrete authoritative value, unchanged. |

Numbers use scaled integers and the world projection's half-away-from-zero rule;
non-finite and out-of-range values are rejected. Coordinate rounding is not a
universal bound on area error: that also depends on perimeter and vertex count.
A C++ encoder reproduces these hashes; native calculation and parity and
performance validation remain future work; this reference does not transfer
authority to the native engine.


### Buildings reference projection v1

The detached BuildingV2 projection contains identity, massing, and lifecycle
sections, each with its own hash and a hash of the complete projection. Buildings
and parcel references sort by ID; approved uses sort lexicographically. Floors
and use allocations retain their authoritative order. Footprints use the
cadastre ring normalization. Legacy buildings and caches are excluded. JSON
keys are sorted and UTF-8 FNV-1a hashes use the world reference contract.

| Field | Decimal places | Rationale |
| --- | ---: | --- |
| Footprint coordinates, areas, dimensions, ratios, conditions, costs, progress and other continuous values | 6 | Scaled integers at six decimal places. |
| Tick durations: ageTicks, deferredMaintenanceTicks, vacancyDurationTicks | 6 | Accumulators measured in ticks, which may be fractional; vacancy decay can subtract a quarter cadence. |
| Tick timestamps: approvalTick, lastMajorRenovationTick, startedTick, completionTick | integer | Points on the simulation timeline must be safe integers. |
| stories, yearBuilt, level, residentialUnits, jobs, hotelRooms | integer | Discrete counts, floor levels and years must be safe integers. |

Values use half-away-from-zero rounding, with non-finite and unsafe scaled
values rejected. This is a reference contract, not native parity or an authority
transfer.

### Transportation reference projection v1

The reference hashes five sections: network, control, routing, parking and
incidents. V10 persists control overrides, movement queues, released vehicles,
service credits and last stepped ticks; routing cost state and its epoch;
parking facilities and reservations; and incident state. Signal phase is
calculated from the simulation tick, so there is no independent stored phase.
The complete tick remains part of the enclosing simulation state.

Roads reconstruct the network on load. The network section includes the current
junctions, segments, carriageways, lanes and movements, including restrictions,
as a separately identifiable deterministic derivation. It excludes store revision
and cost counters, which reflect rebuild history rather than persisted network
state. The routing section includes the distinct persisted dynamic-routing epoch
and cost state. Routing and path caches, lane groups, indexes and rendering data
are excluded. Callers refresh the network from roads before projecting it.
Snapshots provide canonical entity ordering; ordered lane and queue lists retain
their runtime order. JSON keys sort lexicographically, and UTF-8 FNV-1a and
half-away-from-zero scaled integers follow the existing reference contract.

| Field | Decimal places | Rationale |
| --- | ---: | --- |
| Tick timestamps (queued, last stepped, incident start/end/current and reservation release) | integer | Discrete safe integer timeline points. |
| Routing epoch, lane ordinal and permissions, parking capacity and occupancy | integer | Discrete safe integers. |
| Coordinates, lengths, speeds, conditions, capacities per minute, prices, rates, costs, tick durations, weights and service credits | 6 | Continuous values or accumulators. |

Non-finite and unsafe scaled values are rejected. This is a TypeScript reference,
not native parity or a transfer of authority.

### Population reference projection v1

The detached projection covers three persisted authorities: the aggregate resident
count, the household registry, and life-cycle accumulators. The aggregate count
controls housing placements; household cohorts follow placed residents. People
are weighted cohorts, not individual records, and people summaries are derived and
excluded. Cohorts sort by building ID, income band, tenure and household type;
object keys sort lexicographically. Section and full hashes use the same UTF-8
FNV-1a and half-away-from-zero scaled integer contract as the world reference.

| Field | Decimal places | Rationale |
| --- | ---: | --- |
| Aggregate population count | integer | Discrete residents; must be a safe integer. |
| Settlement and life-cycle timestamps | integer | Whole tick timeline points; must be safe integers. |
| Savings and debt | integer | Stored as cents per household; must be safe integers. |
| Cohort household weights, formed households, life-cycle event totals and carried fractions | 6 | Weighted cohorts and their event totals can be fractional. |

Non-finite and unsafe scaled values are rejected. This reference does not claim
native parity or transfer authority.

### Economy reference projection v1

The detached reference projects only the persisted `FirmAccountsSystem` snapshot,
with separate firm accounts and economic ledger sections. Accounts sort by firm
ID using JavaScript string order; object keys sort lexicographically. The ledger
contains named balances, cumulative flows, write-offs and insolvencies. Firm cash
and named balances together sum to zero. FNV-1a hashes and numeric handling follow
the existing reference contract. IDs and sector identifiers in this snapshot are
strings. There are no tick fields or real-valued quantities in this snapshot.

| Field | Decimal places | Rationale |
| --- | ---: | --- |
| Cash, debt, statements, cumulative revenue and profit, ledger balances and flows, write-offs | integer | Persisted in cents; safe integers are required. |
| Account cycles and insolvencies | integer | Discrete counts; safe integers are required. |

A seeded live city with firm settlement was checked against the snapshot. No
fractional-dollar money fields appear in this authority. `RealEstateRegistry`,
`PropertyMarkets`, `MortgageBook` and `DevelopmentFinanceBook` are excluded:
construction finance is being reworked and belongs to a later economy v2 scope.
This reference does not claim native parity or transfer authority.

### Services reference projection v1

The detached projection covers persisted facilities, funding and fiscal ratio;
institution staffing, condition, healthcare intake and waste logistics; service
vehicles and dispatch jobs, including their next IDs. Each authority has its own
section hash. Entity records sort by stable ID; healthcare stays sort by facility,
release tick and patient count. Vehicle routes retain their path order. Healthcare
waiting groups have no ID and retain persisted order: since #173 admission is first
come, first served by arrival tick and insertion sequence. Object keys sort in
JavaScript order and hashes use the existing UTF-8 FNV-1a contract. Derived views,
caches and recomputed education enrollment are excluded.

| Field family | Decimal places | Rationale |
| --- | ---: | --- |
| Coordinates, IDs/counters, staff, patients, tick timestamps, stay durations, vehicle edge index and accumulated delay | integer | Discrete values must be safe integers. IDs themselves are strings. |
| Conditions, funding, fiscal ratio, severity, smoothed wait, waste quantities, speed and vehicle progress/service durations | 6 | Continuous values and durations, encoded as scaled integers. |

The institution snapshot synchronizes newly placed facilities, creating opening
records if necessary; projection therefore has an idempotent side effect. A
seeded twin-core test checks the next tick's save remains identical. Vehicle edge
progress can be fractional when set to travel time. Non-finite and unsafe scaled
values are rejected. This is a TypeScript reference, with no native parity claim
or authority transfer.

### First-wave reference status

| Domain | TypeScript reference and C++ encoder |
| --- | --- |
| World | v2 |
| Cadastre | v1 |
| Buildings | v1 |
| Transportation | v1 |
| Population | v1 |
| Households | v1 |
| Real estate | v1 |
| Property markets | v1 |
| Economy | v1 |
| Services | v1 |
| Utilities | v1 |
