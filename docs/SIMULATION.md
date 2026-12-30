# Simulation — Urban Fabric Runtime

## Deterministic execution

`City::step` in `engine/prism/city/src/city/tick.rs` lets one tick pass. It goes through the table `City::SYSTEMS` from top to bottom. Each system has a name and runs at one of these times:

- every tick: streets, services, calls and crews, the economy, journeys, traffic and building sites;
- every round (10 ticks): needs for services, developers, visitors, renovations, water and sewage, breakdowns, floods and earthquakes;
- every month (50 ticks): the budget and moves, wear of buildings, property, money of households, courts, elections and all that people ask of the city;
- also every month, but 20 ticks before its end, so that no tick takes too long: births and deaths, long illness and attendance at schools;
- every 250 ticks: the land market.

Most systems read what others wrote in the same tick, so another order is another game. `engine/prism/game/tests/futures.txt` fails if it changes. `cargo run --release -p prism-game --example pace` shows how long each system takes, and `game/tests/pace.rs` fails if ticks [take much longer](PERFORMANCE_BUDGETS.md).

Between two ticks, players change the city only through the edits in `city/src/city/edits.rs`, which are noted in a journal. The same city with the same edits at the same ticks always has the same future, also on another machine. See [Recordings](KRN06_RECORDINGS.md) and [ADR 0009](adr/0009-journal-and-systems.md).

## Physical world and land authority

The simulation now distinguishes three coordinate/authority layers:

1. `WorldFoundation` — authoritative terrain, hydrology, geography, and physical world composition;
2. `CadastralGraph` — authoritative legal parcel topology in world-meter coordinates;
3. legacy grid/lot adapters — compatibility addressing for inherited cell-based gameplay.

A parcel is not required to map one-to-one to a legacy lot. Compatible frontage cells may merge into one cadastral parcel while the legacy facade continues exposing stable `lot:x,y` identifiers.

Legacy road/zoning edits that affect land call `SimulationCore.rebuildCadastreFromLegacyState()`. That rebuild creates the canonical parcel state first and then refreshes the legacy lot projection from the cadastre.

## Urban Fabric development loop

Parcel-authoritative development uses the following causal path:

```text
parcel geometry + frontage/access
  + parcel zoning
  + physical-world site conditions
    → buildable envelope
    → massing candidates
    → zoning compliance
    → parcel economics / HBU / redevelopment diagnostics
    → developer bids and award
    → canonical BuildingV2
```

### Buildable envelope

`BuildableEnvelopeSystem` applies dimensional controls such as setbacks, coverage, FAR, height, and minimum parcel dimensions to the actual parcel polygon. Setbacks can create disconnected buildable pieces; the deterministic legal result retains the valid dominant geometry and reports constraints rather than inventing floor area.

### Zoning compliance

`ZoningComplianceSystem` validates physical massing independently across footprint, height, FAR, coverage, setbacks, and use allocation. Illegal candidates do not proceed to developer bidding.

### Building massing

`BuildingMassingSystem` produces deterministic physical candidates from the legal envelope. Candidate identity remains distinct through underwriting and developer awards, so materially different massings on the same parcel do not collapse into one opportunity.

Mixed-use candidates allocate usable floor area by permitted use. Residential capacity, jobs, utilities, tax base, project cost, and other downstream values derive from physical floor area rather than a hidden cell-density multiplier.

### Developer market

Developer bidding remains capital- and hurdle-constrained. Urban Fabric opportunities use canonical parcel identity even when several legacy frontage lots project over that parcel. Active commitments prevent duplicate simultaneous awards for the same physical opportunity.

Successful runtime development materializes canonical `BuildingV2` state while inherited building records remain available where legacy systems still require them.

## BuildingV2 and lifecycle

Canonical buildings persist:

- stable building ID;
- parcel IDs;
- footprint;
- typology;
- gross/usable floor area;
- stories, height, realized FAR, coverage;
- floor/use allocations;
- entitlement;
- lifecycle state;
- optional project/developer/owner metadata.

Physical lifecycle state models condition, effective age, maintenance needs/backlog, vacancy/distress influence, renovation, and redevelopment. It is not duplicated as an independent second condition authority on the same building.

Adequate maintenance slows deterioration. Persistent vacancy increases distress. Major renovation/adaptive reuse must clear economic and zoning constraints, and relocation-dependent work cannot bypass displacement safeguards.

These systems are live. The kernel runs `urban-fabric.renovation` every 10 ticks, `urban-fabric.lifecycle` every 50 ticks, and `urban-fabric.market` every 250 ticks, all after the inherited city tick. Lifecycle aging funds maintenance from building occupancy (residents for housing, filled firm jobs otherwise) and applies utility/service and flood stress. The annual market pass maintains property holdings, evaluates highest-and-best-use, and starts renovation or adaptive reuse when it is the best risk-adjusted strategy; vacancy-requiring scopes start only when the building has no residents or firm. Renovation cost uses the typology replacement-cost basis shared with the development pro forma, and only retires the deferred-maintenance backlog up to its own spend. Site assembly candidates are evaluated live but not executed automatically.

## Redevelopment and relocation safeguards

Physical redevelopment pressure is an explainable derived signal. Drivers can include:

- unused legal FAR;
- building deterioration/effective age;
- demand and market value;
- profitable replacement massing;
- upzoning or higher legal intensity.

Friction can include:

- demolition cost;
- acquisition cost;
- relocation burden;
- preservation constraints;
- insufficient developer return;
- unresolved displacement.

A project cannot enter demolition while canonical household displacement requirements remain unresolved. Existing housing relocation conservation rules continue to govern occupied residential redevelopment.

## Cadastral runtime mutations

`SimulationCore.cadastralMutations` exposes `CadastralRuntimeMutationService` as the safe runtime boundary for:

- parcel split;
- parcel assembly;
- easement creation/removal;
- right-of-way dedication.

`CadastralMutationSystem` remains the low-level geometry/topology engine, but it runs against a cloned `CadastralGraph` during runtime mutation staging rather than being exposed as a raw live-graph shortcut.

For a mutation that can retire parcel IDs, the runtime service captures the original cadastre, parcel zoning assignments, canonical `BuildingV2` list, and property-market snapshot before staging. It then:

1. runs the requested cadastral operation on the staged graph;
2. resolves building parcel references geometrically and preserves surviving building identity/lifecycle state;
3. rewrites or validates parcel zoning assignments;
4. rewrites current property holdings while preserving historical transaction rows;
5. validates historical transaction parcel IDs against staged cadastral lineage;
6. proves the legacy `LotSystem` projection can be rebuilt;
7. commits live owners in deterministic fixed order.

The live commit order is cadastre → zoning → canonical buildings → property market → rebuilt legacy lots. If any live commit stage throws, the service restores every original authoritative snapshot and rebuilds the lot facade from the restored cadastre before returning `runtime-commit-rollback`.

Area accounting remains explicit. Split and assembly conserve private land area; right-of-way dedication transfers area out of private parcels and the combined controlled private + dedicated ROW area must remain conserved within geometry tolerance.

Lineage records retired and resulting parcel IDs so legal history is deterministic and auditable. Easement create/remove uses the same transaction boundary even though it does not normally retire parcel IDs.

## Property market and site assembly

`PropertyMarketSystem` owns canonical current parcel holdings and transactions. Multi-parcel transfers validate seller ownership before committing, preventing partial ownership changes.

Current holdings must point to live parcels. Historical property transactions keep the parcel IDs that were legal when the transaction occurred; after a later split, assembly, or right-of-way dedication, those retired IDs remain valid only when `CadastralGraph` lineage recognizes them.

`SiteAssemblySystem` evaluates bounded adjacent parcel sets. Assembly is economically interesting only when geometric/development uplift exceeds acquisition friction; candidate enumeration is deterministic and currently bounded to four parcels.

## Transportation, services, transit, and freight

Urban Fabric does not replace the existing mobility or service authorities.

Road congestion remains based on weighted traffic over real network capacity. Emergency/service, transit, commuter, and freight vehicles contribute to the shared network according to their established rules.

Public-service accessibility still derives from reachable network facilities and capacity. Transit choice still uses deterministic generalized cost and finite capacity/queues. Firms and freight remain explicit establishment/cargo systems with conserved inventory and routed vehicles.

Parcel frontage/access may consume transportation information, but cadastral geometry does not manufacture traffic, accessibility, service, or freight outcomes. Right-of-way dedication in 2R changes legal land only; 3R remains responsible for transportation-network authority.

## World Foundation interaction

Generated terrain preparation multipliers continue to affect real construction economics. `WorldFoundation` remains static under ordinary city ticks; explicit operations such as `runDesignStorm()` mutate only the appropriate world/flood authority.

Urban Fabric coordinates are measured in the same physical world coordinate system, but parcels do not duplicate terrain or geography data.

## Persistence and continuation

Saves have the format `SAVE_FORMAT` in `engine/prism/domain/src/compat/city_save.rs`; Save V9 is one carried layer in them. The continuation sequence restores:

1. inherited V8/World Foundation and legacy city state;
2. canonical cadastral topology and lineage;
3. legacy lots rebuilt from the restored cadastre;
4. validated live parcel zoning assignments;
5. canonical `BuildingV2` records;
6. property-market state with historical transaction IDs validated against cadastral lineage.

The Task 13 runtime-mutation work did not introduce Save V10 and did not change the `0.9.0-urban-fabric` schema.

Derived envelopes, massing candidates, overlay state, route caches, and other recomputable diagnostics are rebuilt rather than persisted.

## Presentation

Urban Fabric presentation is analytical and read-only:

- cadastre overlay;
- zoning-envelope overlay;
- redevelopment overlay;
- canonical parcel inspector.

Clicking while an Urban Fabric overlay is active resolves one canonical parcel ID and the inspector renders from that exact ID. Overlay selection never mutates legal or economic authority.

## Simulation invariants

The current Urban Fabric tranche requires:

- cadastral topology valid after every committed mutation;
- no overlapping private parcel interiors;
- valid frontage/access/easement/lineage references;
- identical cores plus identical mutation sequences produce deep-equal results and canonical snapshots;
- failed geometry operations leave state unchanged;
- a live commit fault rolls back cadastre, zoning, canonical buildings, property state, and derived lots byte-for-byte;
- canonical building/property/zoning live references point to existing parcels after runtime mutation and continuation;
- historical property transactions retain truthful retired parcel IDs through lineage rather than being rewritten;
- surviving canonical building identity/lifecycle state remains stable through parcel rewrites and later `core.step()` calls;
- legacy lot compatibility cannot overwrite canonical parcel identity;
- redevelopment cannot bypass relocation safeguards;
- Save V9 continuation preserves canonical parcel and building identity;
- ordinary rendering/UI activity cannot mutate simulation authority.

## Profits of firms

Firms settle their books every 250 ticks. Their profit is what they sold, less the goods that are gone, wages, rent, utilities, water, freight, taxes and interest.

- **Goods in stock are no loss.** A firm that opens fills its store first, often on credit. That costs money, but the goods are still there. They become a cost once they are sold, used up or gone bad. Work adds no value to goods until they are sold.
- **Shops ask 75% more than they pay.** From that they pay wages, rent and taxes. Usual prices are $8 for industrial inputs, $16 for manufactured goods and $24 for consumer goods. They rise and fall with what firms have in stock, see [Prices, wages and the money of households](ECO08_PRICES.md).

A firm of any kind with all workers, good services and enough goods earns more than it spends, before freight. For factories and warehouses little is left, so those with vacancies, poor services or long ways still lose money and close in the end. Shops can stand more.
