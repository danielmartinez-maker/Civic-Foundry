# Known Issues & Technical Debt

[← Wiki Home](Home.md)

This page summarizes the current source-level bug/risk audit. It is not a claim that every remaining item has a reproduced runtime failure; confidence varies by finding.

## Stack 0 — authoritative-state findings resolved

The Stack 0 stabilization pass closes the P0 cross-system invariant findings that previously blocked further Transportation 3R work:

- **CF-006 / CF-007 / CF-008 / CF-009:** legacy road/zoning rebuilds now reconcile against canonical parcel authority, preserve geometry-stable parcel identity plus owner/history, preserve canonical easements/lineage, and reject protected topology changes transactionally. Canonical building projection is reconciled only after the cadastral transaction commits.
- **SIM-001 / SIM-002:** commute and shopping trip cohorts now use exact proportional weights so aggregate generated demand equals the requested employed/shopper pools. The frozen legacy compatibility engine explicitly retains its historical rounded weighting.
- **SIM-007:** failed transit runs recover onboard passenger cohorts into the authoritative passenger queues before vehicle deletion, preserving cohort identity, weight, destination, and transfer state.
- **SIM-013 / SIM-014 / SIM-015:** compound development/bulldoze operations and kernel ticks now have explicit rollback boundaries. Kernel rollback restores clock, pending commands, event journal, random streams, and registered authoritative domain participants before fail-stop state is recorded.
- **SIM-016 / SIM-017:** delivery and cancellation of already-conserved in-transit freight restore cargo without storage-capacity clipping, preventing goods from disappearing at a full destination/return inventory.
- **Save V9 hydration hardening:** adversarial duplicate, dangling, stale, malformed, and non-finite state is rejected at the existing cadastre, service/utility/traffic, transit, firm/freight/order/inventory, and property/building ownership seams without changing the Save V9 schema or game version.

Regression coverage includes cadastral identity/history preservation and protected-change rejection, exact trip/freight conservation, forced compound rollback, transit passenger recovery, adversarial Save V9 hydration, deterministic continuation, and the frozen V7 compatibility oracle.

The earlier standalone fix PRs for these findings — #110 (`fix/trip-demand-conservation`), #109 (`fix/conservation-state-loss`), and #104 (`fix/cadastral-integrity-tranche-1`) — are fully superseded by Stack 0: their behavior and their regression tests (`tests/trip-demand-conservation.test.ts`, `tests/conservation-regressions.test.ts`, `tests/cadastral-legacy-rebuild.test.ts`) are already on `main`, and Stack 0's protected-parcel rebuild reconciliation is a strict superset of #104's no-op fingerprint check.

## Urban Fabric live loop — now driven by the kernel tick

Lifecycle, renovation/adaptive reuse, property-market advancement, highest-and-best-use, and site-assembly evaluation now run inside the deterministic `SimulationKernel` tick as three systems ordered after `legacy-v7-city`:

| Kernel system | Cadence | Work |
|---|---|---|
| `urban-fabric.renovation` | every 10 ticks | advance active renovation / adaptive-reuse projects to progress or completion |
| `urban-fabric.lifecycle` | every 50 ticks | age every standing `BuildingV2` (maintenance funding from occupancy, vacancy, utility/service stress, flood exposure) |
| `urban-fabric.market` | every 250 ticks | establish/release/revalue property holdings, evaluate highest-and-best-use per stabilized building, start feasible renovation or adaptive reuse, search site-assembly candidates |

Decisions are pure functions of authoritative state iterated in canonical-ID order, so the passes draw no random stream. All results persist through existing Save V9 fields (`buildingsV2` lifecycle/project/entitlement and `propertyMarket` holdings); highest-and-best-use verdicts and pass counters are non-persisted diagnostics (`SimulationCore.urbanFabricLive`). A failing pass faults the kernel and the authoritative checkpoint rolls back the whole tick. Coverage lives in `tests/urban-fabric-runtime-authority.test.ts` (seeded-city advancement, twin-run determinism, save → load → continue equivalence, injected-failure rollback, 4,000-tick invariant soak).

Remaining Urban Fabric live-loop gaps:

- **Site assembly is evaluated live but not executed automatically.** `SimulationCore.executeSiteAssembly()` acquires the added parcels (`assembly` property transactions) and merges them through `CadastralRuntimeMutationService` atomically, but the tick does not call it: `LegacyCadastreRebuildService` rejects every later legacy road/zoning edit that changes the parcel projection anywhere on the map whenever a protected parcel carries canonical-only topology (an assembly or split result). Automatic assembly would therefore silently lock the player out of zoning. Lifting this needs local (per-block) reconciliation of canonical-only topology in the rebuild service.
- **Lifecycle does not yet feed back into inherited gameplay.** Condition, distress, and renovation status shape Urban Fabric valuation and decisions but do not change legacy rents, housing quality, tax base, or redevelopment pressure.
- **Non-residential relocation is coarse.** A commercial/industrial building counts as relocation-complete only when no firm occupies it, so vacancy-requiring renovation scopes and adaptive reuse apply to vacant non-residential stock only.
- **Kernel random streams are not persisted.** Save V9 excludes `SimulationKernel.random`; any future live Urban Fabric behavior that needs randomness requires either a new persisted stream state (a schema change) or stateless derivation from authoritative state.
- **Ownership is synthetic.** Built parcels receive deterministic original-owner holdings (`owner:<parcelId>`); there is no investor/household owner population or voluntary sale market yet.

## Major integration gaps

Transportation still has correctness and integration work beyond Stack 0, including congestion dimensionality, broader transit fallback/capacity/reliability behavior, mixed road-direction behavior, and future Transportation 3R scope.

Save/hydration validation is materially stronger after Stack 0, but future schema versions and newly introduced domains must continue adding cross-reference validation at their authoritative ownership seams.

## Presentation debt

Several GPU overlays currently collapse complex spatial data into uniform full-map tints. Urban Fabric diagnostics and canonical `BuildingV2` massing are incompletely represented in the production renderer, and transit stops/stations have presentation gaps.

## Performance debt

Key scaling concerns include expensive canonical-building reconciliation, global spatial building lookup work, full world-layer reconstruction every animation frame, and repeated freight pathfinding.

## Repository engineering risks

- local `npm run verify` does not cover every browser/visual smoke suite used by CI;
- the primary TypeScript project does not typecheck tests;
- `main` is currently unprotected.

## Systemic pattern

The dominant defect pattern remains **integration-boundary failure**: cadastre↔legacy lots, parcels↔properties↔buildings, development↔economy↔housing, traffic↔transit↔services, freight↔inventory, save payloads↔live invariants, and simulation state↔GPU presentation.

The project should continue prioritizing cross-domain invariant tests, transaction boundaries, adversarial save mutation, deterministic long-horizon soak tests, and large-city profiling.
