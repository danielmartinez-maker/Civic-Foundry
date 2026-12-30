# Civic Foundry Architecture

## Runtime boundary

Civic Foundry uses progressive replacement rather than a clean-slate rewrite. Urban Fabric 2.0 makes legal parcel geometry authoritative while preserving the existing playable city behind explicit compatibility seams.

Current high-level path:

```text
Electron desktop host (optional local shell)
  → GameApp
    → SimulationCore facade
      → SimulationKernel
      → WorldFoundation                  physical/geographic authority
      → CadastralGraph                   legal-land authority
      → CadastralRuntimeMutationService  cross-domain land transaction boundary
      → parcel zoning / envelopes / massing / BuildingV2 / property systems
      → legacy city compatibility domains
    → GpuWorldRenderer
      → WebGL 2                          read-only presentation
```

`SimulationCore` remains the public gameplay facade. `SimulationKernel` owns deterministic tick execution. `WorldFoundation` remains the sole physical/geographic authority. `CadastralGraph` owns legal parcels and their topology. `CadastralRuntimeMutationService` coordinates runtime geometry changes across the owners that reference parcel IDs. Legacy grid lots remain available only as a derived compatibility view.

The Electron process is a local application host only. It does not own simulation state, persistence state, or gameplay authority, and the current desktop tranche exposes no generic IPC bridge. The browser development target and Electron desktop target execute the same built application.

Players run the Rust game in `engine/prism/`, compiled to WebAssembly. Its crates are `domain` (saves and shared types), `world` (ground, water and climate), `city` (the simulation), `game` (texts of panels and what the map shows, without a browser) and `web` (the page and WebGL). This page uses the names that the systems had in the TypeScript game, which is [retired](adr/0005-retire-typescript.md). [Prism in Rust](PRISM_RUST.md#where-the-systems-of-the-old-game-are) says where each now is.

## Maps that ship with the game

`city/src/maps.rs` makes each map as a terrain raster from a fixed seed, with arithmetic and square roots only, so that all machines get the same bits. `City::mountain_valley()` founds a city on it in the way of an imported raster. A save holds the land itself and `mountain-valley` as its scenario, so later changes to the map do not reach cities that were begun on it.

## Populated sandbox

`SimulationCore.createLivingCity()` builds a separate candidate from the starter road grid with 500,000 in initial funds. It establishes 40 occupied frontage sites using the building and cadastre APIs, initializes 160 residents and reconciles housing. Utilities, services and four stops go through normal paid commands. The existing scheduler runs 110 ticks before play, including the first travel demand update. No scenario-specific tick rules, trip generators, checkpoints or save fields are added.

The City panel uses active traffic, municipal, surface transit and freight vehicle positions and current walking and cycling poses. It excludes decorative street figures and idle fleet units. These are vehicle or journey counts, not population totals. Trip weights remain with mobility. Walking and cycling traces are transient and return with newly scheduled journeys after loading.

## Authority matrix

Entity identity is scoped to its authoritative owner. Buildings on lots have a typed, generational `BuildingId`, which `Buildings` owns and which never names another building after a demolition, not even one on the same lot ([ADR 0008](adr/0008-kernel-authority.md)); all other entities, and most references to buildings, still use names, cells or counters until KRN-07 and KRN-08. Cross-domain consumers preserve full opaque IDs and resolve typed references through that owner; canonical and legacy compatibility identities remain separate. The [identifier policy and checked save allocation record](KRN01_ENTITY_COUNTERS.md) document the existing counter contracts and the repository integration procedure. The allocation gate reads the live serializer; it creates no runtime authority or persisted state.

### `WorldFoundation`

Owns:

- generated/legacy world mode and world seed/configuration;
- physical terrain and engineering properties;
- geography hierarchy `Region → Municipality → District → Neighborhood → Block`;
- hydrology, drainage, flood susceptibility, and latest design-storm result;
- geography/channel spatial indexing;
- the terrain compatibility projection consumed by older systems.

It does **not** own parcels, zoning entitlements, buildings, property ownership, roads, transport operations, firms, households, or municipal finance.

WorldFoundation owns terrain sculpting revisions and input buildability permissions. `SimulationCore.quoteTerrainSculpt` adds infrastructure and legal-land guards; `sculptTerrain` validates the displayed revision/price, debits the treasury and publishes the owner candidate atomically. TerrainField, HydrologyModel and the retained TerrainGrid replace immutable backing arrays while preserving shared facade identities. Transaction checkpoints share those immutable arrays and restore world/projection before roads. Water-intake channel caches follow hydrology state identity, including rollback. GPU terrain caches include the edit revision. Existing design-storm results remain historical until another explicit storm is run. See [WLD-01](WLD01_TERRAIN_SCULPTING.md).

`WorldFoundation.geologicalSurveyAt` derives in-place upper-stratum and dry-cut quantities directly from existing terrain soil/bedrock/groundwater and cell area. `HydrologyModel.surveyAt` follows the live D8 receiver graph and derives contributing/basin area and channel/path lengths in meters; `WorldFoundation.watershedSurveyAt` labels the actual outlet. These are read models with no mutable cache, stockpile, extraction authority, tick system or persisted state. Bounded traversal returns unavailable for inconsistent selected topology. The terrain inspector only reads these APIs. See [WLD-02](WLD02_GEOLOGY_WATERSHEDS.md).

### `CadastralGraph`

Owns the canonical legal-land topology:

- parcel nodes and shared boundary edges;
- block-to-parcel membership;
- parcel polygons, area, centroid, frontage, access, zoning-district identity, owner identity, and parent lineage;
- easements;
- lineage generated by parcel split, assembly, and right-of-way dedication.

A legal parcel may span multiple legacy cells. Conversely, the compatibility layer may expose multiple legacy lot IDs over one canonical parcel. The two identity spaces are intentionally not conflated.

### Parcel zoning and development systems

Urban Fabric services owned by `SimulationCore` include:

- `BuildableEnvelopeSystem`;
- `ZoningComplianceSystem`;
- `BuildingMassingSystem`;
- `BuildingLifecycleSystem`;
- `RenovationSystem`;
- `HighestBestUseSystem`;
- `PropertyMarketSystem`;
- `SiteAssemblySystem`;
- `CadastralRuntimeMutationService`.

Parcel-level dimensional zoning is stored independently of legacy cell paint. The base district catalog supplies dimensional controls such as permitted uses, FAR, height, coverage, setbacks, parcel-dimension requirements, and minimum off-street parking by use (spaces per 100 m² of gross floor area, reduced in downtown districts). Parking is derived only: `BuildableEnvelopeSystem` exposes the spaces required at maximum gross floor area (highest permitted-use rate) and the spaces provided at maximum footprint: surface spaces on the uncovered site area (25 m² per space including circulation, `PARKING_AREA_PER_SPACE_M2`) plus a curb credit from street frontage (one space per 6 m, `CURB_SPACE_LENGTH_METERS`), so street-wall development with almost no uncovered area is not parking-illegal by construction; the credit applies in every district because district policy already lives in the requirement rates, and it is a derived compliance credit only, not curb inventory (the transportation curb model stays authoritative for actual curb facilities); `ZoningComplianceSystem` assesses a candidate on its share-weighted requirement when floor area by use is known, otherwise the highest applicable rate, and reports a `parking` violation on shortfall. Massing filters parking-illegal candidates, development feasibility surfaces a `parking-shortfall` diagnostic, adaptive reuse rejects destination uses whose parking cannot be provided, and the parcel inspector shows required/provided/shortfall for the max envelope and any existing buildings. No parking-control state is persisted. Existing legacy R/C/I zoning remains a compatibility input and migration seam.

### `BuildingSystem`

`BuildingSystem` has two deliberately separate stores:

1. legacy buildings used by inherited gameplay/save compatibility;
2. canonical `BuildingV2` records used by Urban Fabric.

`BuildingV2` retains parcel identity, physical footprint, massing, floor/use allocation, entitlement, lifecycle, and optional project metadata. Canonical reads return isolated copies and deterministic ordering. Spatial lookup can resolve a canonical building through a legacy cell without changing its canonical ID.

## Canonical parcel generation and lot compatibility

Legacy road/zoning edits rebuild cadastral state through `SimulationCore.rebuildCadastreFromLegacyState()`.

The parcel generator can group compatible road-fronting legacy cells into one canonical parcel. After the cadastre is rebuilt, `LotSystem.rebuildFromCadastre()` projects parcel frontage back into stable `lot:x,y` compatibility records.

This preserves historical V7/V8 lot/building identity where required while preventing `LotSystem` from becoming a second land authority.

Key rule:

> The cadastre decides what land exists; the lot facade decides how older cell-based systems address compatible frontage cells.

## Cadastral mutation model

`CadastralMutationSystem` remains the low-level geometry engine. It implements legal operations against a candidate `CadastralGraph` snapshot:

- split parcel;
- assemble adjacent compatible parcels;
- create/remove easements;
- dedicate right-of-way.

Low-level mutation rules are transactional within cadastral authority:

1. construct candidate geometry/topology;
2. validate area conservation, ownership/district constraints, adjacency, geometry, access, and lineage;
3. validate the entire candidate cadastral snapshot;
4. replace graph state only when validation succeeds.

Runtime safety requires more than graph validity because canonical buildings, parcel zoning assignments, property holdings, and the legacy lot facade also reference parcel identity. `SimulationCore.cadastralMutations` therefore exposes `CadastralRuntimeMutationService` as the only public cross-domain mutation boundary.

For split, assembly, and right-of-way operations the coordinator:

1. snapshots cadastre, parcel zoning, canonical `BuildingV2`, and property-market state;
2. runs the requested low-level mutation on a cloned graph;
3. deterministically stages all dependent parcel-reference rewrites;
4. validates building containment, zoning/property consistency, historical transaction lineage, and a temporary `LotSystem` projection before touching live owners;
5. commits cadastre → zoning → buildings → property → derived lots in fixed order;
6. restores every original authoritative snapshot and rebuilds lots if any live commit stage throws.

Easement create/remove follows the same boundary even though no parcel IDs retire. A failed runtime mutation returns `runtime-commit-rollback` when a live commit failure is recovered, and partial cross-domain state is not allowed to escape.

`LotSystem` is never a transaction source of truth. Rollback restores authoritative owners first and derives the lot facade again from the restored cadastre.

## Development pipeline

The runtime development path is parcel-authoritative:

```text
Cadastral parcel
  → effective parcel zoning
  → buildable envelope
  → physical massing candidates
  → zoning compliance
  → parcel economics / highest-and-best-use
  → developer bidding and award
  → canonical BuildingV2 materialization
```

Physical candidate identity is retained through bidding so two different legal massings on the same parcel cannot collapse into one indistinguishable opportunity.

Legacy lot-based APIs remain available where inherited systems still require them, but new Urban Fabric development decisions originate from canonical parcel identity.

## Building lifecycle, renovation, and redevelopment

Urban Fabric adds physical lifecycle state without duplicating authority on `BuildingV2`. Condition, effective age, maintenance need/backlog, vacancy/distress inputs, and redevelopment economics feed deterministic decisions.

Renovation/adaptive reuse and redevelopment are constrained by zoning, project economics, and relocation safeguards. Redevelopment cannot enter demolition while canonical displacement requirements remain unresolved.

Site assembly is evaluated only when the geometric/economic uplift exceeds acquisition friction and remains bounded to deterministic parcel sets.

### Live kernel scheduling

`SimulationCore` registers three kernel systems after the inherited `legacy-v7-city` system, so they read freshly refreshed city snapshots in the same tick:

```text
legacy-v7-city            every tick
  → urban-fabric.renovation  every 10 ticks   advance renovation / adaptive-reuse projects
  → urban-fabric.lifecycle   every 50 ticks   age standing BuildingV2 (BuildingLifecycleSystem)
  → urban-fabric.market      every 250 ticks  property holdings → highest-and-best-use →
                                              renovation / adaptive-reuse starts → assembly search
```

Each lifecycle and market pass first re-runs the canonical building projection so the `BuildingV2` store is current regardless of how `step()` calls are chunked. Passes iterate canonical IDs in ordinal order and are pure functions of authoritative state; they draw no random stream because kernel RNG state is not part of Save V9. Writes go only through `BuildingSystem.restoreV2`, `PropertyMarketSystem`, and — for legal-land changes — `CadastralRuntimeMutationService`. Because the passes run inside the kernel tick, the registered authoritative transaction checkpoint rolls back the entire tick on failure.

Property holdings are established for parcels carrying a canonical building (deterministic original owner `owner:<parcelId>`), revalued annually from land plus stabilized improvement value net of maintenance backlog, and released again when the parcel no longer carries a building and has no transaction history, so a cleared parcel is not left protected against legacy re-zoning. Highest-and-best-use compares hold, renovation, adaptive reuse, the inherited redevelopment opportunity's residual land value, and site assembly. Renovation and adaptive reuse are started by the market pass; redevelopment remains owned by the inherited redevelopment execution pipeline; site assembly is evaluated but executed only through the explicit `SimulationCore.executeSiteAssembly()` path (see the wiki known-issues page for why it is not automatic).

## Property market

`PropertyMarketSystem` owns canonical current parcel holdings and recorded property transactions for the Urban Fabric layer. Transactions validate ownership and commit atomically across multi-parcel transfers.

Current holdings must always reference live parcels. Historical transaction rows are intentionally not rewritten when a parcel later splits, assembles, or loses right-of-way area. Save/runtime validation accepts those retired parcel IDs only when `CadastralGraph` lineage proves they are historical legal parcels.

Property state is persisted in Save V9; live parcel references remain strict while historical transaction truth is validated through lineage.

## World Foundation compatibility

Urban Fabric does not supersede Phase 1R. `WorldFoundation` still resolves before inherited gameplay construction and supplies `core.terrain` through its compatibility adapter. The live core registers the `world-foundation-dimensions` kernel invariant in `SimulationCoreBase.ts` every 100 ticks; it throws when the world's terrain dimensions diverge from the compatibility terrain's.

Generated terrain preparation costs continue to affect road construction and development underwriting. Ordinary city ticks do not mutate terrain/hydrology/geography unless an explicit world operation such as a design storm is invoked.

Legal parcels live **inside** the physical world coordinate system; they do not replace or duplicate world geography.

## Transportation boundary

Urban Fabric 2.0 does not transfer transportation authority. Existing road/traffic/transit systems and the later 3R transportation replacement remain separate. Cadastral frontage can reference road access, but the cadastre does not manufacture transportation outcomes.

Right-of-way dedication in 2R changes legal land topology only. It does not create or mutate 3R lane, carriageway, intersection, routing, parking, signal, or crash authority.

## Saves V28 to V34

Each version is the complete previous envelope plus one field. `docs/SAVE_FORMAT.md` has the validation and migration rules.

| Version | Field | Owner |
| --- | --- | --- |
| V28 | `pavementWear` | `Transportation3RRuntime` |
| V29 | `civicResidentStaff` | `CivicInstitutionSystem` |
| V30 | `crossings` | `MobilityScheduler` |
| V31 | `terrainSculpting` | `WorldFoundation` |
| V32 | `privateCarLeftTurnBans` | `Transportation3RRuntime` |
| V33 | `unemploymentDuration` | unemployment duration history on the live core |
| V34 | `isolatedAlternatePowerPlantIds` | `UtilitySystem` |

## Save V22

Save V22 is the complete Save V21 envelope with each `developmentFinance` project persisting `postedDrawCents` and `postedInterestCents` and each `realEstate` owner persisting `constructionDebtCents`: the integer cents actually posted to the property ledger, and the construction loan sub-account they accrued to. The `DevelopmentFinanceBook.advance` pass posts, for each live project in award order, the draw and interest targets at the current tick less the posted balances, so a repeated or misaligned pass is idempotent and a project cancelled between passes stops posting. Cash draws fund the pro forma loan net of its interest carry — the carry is already inside the loan through total cost, so funding it in cash as well would double-count it — and the carry capitalizes into the developer's construction debt with no cash movement, reaching the carry at completion. Construction draws and interest post only to that sub-account, never to general ledger debt, so sale and rent auto-repayment — which repay general debt only — can never consume construction debt mid-build. The targets are snapped to integer cents (draws are the rounded loan net of the rounded carry) so completion construction debt equals `round(loan × 100)` exactly for every loan/carry pair, and each target curve stays non-negative and non-decreasing. Construction debt is not a ledger cash balance, so the cash ledger still sums to zero while interest accrues; the interest settles in cash at closing, when the project repays exactly its posted balances out of its construction debt, which is how the developer bears the carry. Repaying more than the recorded construction debt throws rather than clamping. A project settles when its commitment leaves the developer market: the market notifies the live core synchronously on every release or cancellation, and the core repays and removes the project in sorted award-id order in that same tick — inside the `legacy-v7-city` tick that released it, before `evaluateDevelopmentMarket` and always before the next `real-estate.registry` posting pass, or inside the bulldoze/cancel call that removed it — so no save can carry a project without a live commitment and the registry pass's own reconcile sweep is only a safety net. The `real-estate-units-and-ledger` invariant checks exactly, with no tolerance, that every owner's `constructionDebtCents` equals the sum of its live projects' posted draw and interest balances. The transaction checkpoint already captures the finance and ledger snapshots, posted balances and construction debt included. Loading V21 or older restores posted balances and construction debt at zero and then, during hydration, posts the catch-up for the most recent registry pass exactly as that pass would have, so a migrated save is indistinguishable from a native V22 save at the same tick and no later pass posts it twice. V22 hydration also requires every project to hold a live developer-market commitment, naming the award when it does not — however its balances are forged — and cross-checks every project against that commitment (start tick, developer, completion tick plus boom delay, and schedule span), requiring posted balances to equal the most recent registry pass's targets exactly with no bound-only tier, and a developer with posted balances to exist as a ledger owner, before any candidate state is built. See [SAVE_FORMAT.md](SAVE_FORMAT.md).

## People and households (PER-05)

`Households` in `engine/prism/city/src/households.rs` is the only authority on who lives in the city, where, with whom, what they own and what they do. Its rules of a life are in `city/src/life.rs`, and what a person is in `city/src/people.rs`. Everything that counts people reads it, and the population is the number of its people. The parts that used to own a share of this now only decide:

- `Residents` (`city/src/residents.rs`) picks homes for households in each round, and owns nothing but the totals of moves.
- The labor market (`city/src/economy/labor.rs`) matches workers and firms. `City` gives what it found to `Households::hire`, which keeps the job of each person. A firm only has how many places it filled.
- `City::grow` sets how many people want to come or go. Whole households do so when homes are next chosen.

All that happens by chance asks `people::happens` with the seed, a number, the tick and what it is about. So nothing depends on the order in which people are visited, and no random stream is saved. `Households` counts who lives where at most once after a change. Saves in format 2 hold the people themselves; `city/src/old_people.rs` makes them from the groups of older saves. See [People and households](PER05_PEOPLE.md).

The sections Save V21, Save V20, Phase 8 travel demand and Personhood P1 below describe the old game, with groups of residents. They explain older saves and hold for nothing else.

## Save V21

Save V21 is the complete Save V20 envelope plus `householdLifeCycle`. The kernel system `households.life-cycle` runs every 50 ticks after `households.finance` and calls `advanceLifeCycle()`. That method:

- runs `HouseholdRegistry.lifeCycleMonth`, telling it how much room each building has for each tenure;
- applies the returned births and deaths to the matching housing placements with `HousingRelocationSystem.adjustResidents`;
- changes the population by the same whole number.

The frozen V7 oracle is untouched. A birth needs a place in its building for its tenure: the room callback reports the vacancy left by the legacy refill, and the senior deaths planned this month in the same building and tenure count towards it, so a birth claims the place a death frees in the same month and the next legacy refill cannot give that vacancy to a new arrival instead. Planned births are shared across homes in proportion to their expected births, capped by that effective room and by each home's eligible households, and scaled to a whole number of people; births beyond the effective room do not happen, and at most one whole birth is carried to the next month. Every life-cycle move — coming of age, retirement and children leaving home as well as births and deaths — is drawn from the household weights living in each home at the start of the month, so no move cascades into another move in the same month. The transaction checkpoint captures the life-cycle state. Life-cycle shifts keep money per household inside the registry — children leaving home arrive with a share of their band's starting savings, created the same way — so, like every household balance, this is registry-local shadow money that posts nothing to the ledger (see Save V20).

## Save V20

Save V20 is the complete Save V19 envelope plus `households`. `HouseholdRegistry` (in `src/simulation/population/PopulationSystem.ts`) lives on the live core. Two kernel systems drive it:

- `households.registry` runs every tick after `legacy-v7-city`. It reconciles household cohorts with the housing system's placements, read without copying through `HousingRelocationSystem.allocationsView()`. The registry skips the work when the placements array is unchanged.
- `households.finance` runs every 50 ticks after `real-estate.registry` and settles a month of household money.

The kernel invariant `households-match-housing` runs every 50 ticks and checks the pure validator `validateHouseholdsAgainstHousing` in `PopulationSystem.ts`, modelled on `validateCivicInstitutions`: cohort membership and money must be sound, every cohort must reference a housing placement, each placement's cohort people must equal its placed residents within the 10^-6 relative tolerance (so offsetting errors across buildings fail, unlike the earlier citywide-sum check), and housed plus unplaced residents must account for the aggregate population within the same tolerance. V20-and-later hydration runs the same validator against the candidate core's placements and population before restoring any cohort, and `restoreLifeCycle` bounds each life-event total by what the elapsed months could accrue and by an absolute 10^12 ceiling, with V21 hydration rejecting a last month tick beyond the save clock tick. Outside-tick mutations that change housing placements (bulldoze, road/zone edits, development policy, housing-state restore, site assembly) reconcile households synchronously in the same call, inside the live core's transaction checkpoint where one wraps the mutation, so every genuine save — including one taken immediately after such a mutation — holds consistent households and loads; corrupt or forged V20/V21 saves that earlier hydrators accepted are rejected with a clear error and no partial state (see [SAVE_FORMAT.md](SAVE_FORMAT.md)). People are derived from household membership in `peopleSummary()`. The aggregate `PopulationSystem` count still sets how many residents the housing system places; later Phase 8 slices move that authority to the households. The transaction checkpoint captures the registry. Loading V19 or older forms cohorts from the placements already present; for V6-or-earlier saves there are none to restore, so the V7 migration link seeds placements fresh from the saved population during hydration and cohorts form in the same load — housed, unplaced and people totals match the saved population, while the band/tenure split is the fresh seed placement rather than any drift the original run had accumulated (see [SAVE_FORMAT.md](SAVE_FORMAT.md)). The version-pinned `hydrateCoreV6` envelope reader by itself does not seed housing: its core stays uninitialized until the first tick-time housing sync, because seeding belongs to the V7 link.

Household savings and debt are registry-local shadow balances (accepted Phase 8 audit decision F7): `settleMonth` adjusts cohort savings and debt in integer cents per household with no posting to the property ledger or the treasury, and arrivals are created with starting savings the same way, so settling a month creates and destroys registry money with no counterpart anywhere else. In particular the rent a renter cohort pays inside the registry is not the rent the property ledger collects from its `households` account, and the two are never reconciled. Until household money is wired into the ledger — scoped to a later Phase 8 slice in the roadmap — household balances are a derived demographic display only and must not drive ledger-backed behaviour.

## Phase 8 travel demand (derived; no save change)

Household composition drives travel demand as a pure derivation over the registry — no new persisted state and no save version change (`serializeCore` writes whatever the current head version is; this slice needed none). `deriveTravelDemand` and `buildTravelerSegments` in `src/simulation/traffic/TripGenerationSystem.ts` read the registry's public sorted cohort snapshot and the `TRAVEL_DEMAND_RULES` table in `src/data/economy.ts` (per-mille commute and shopping rates by household type, car non-ownership factors by type, reduced-mobility rates by age group, and the legacy band constants). The live core caches the derivation in `SimulationCoreBase` keyed on the registry's cohort revision (`HouseholdRegistry.revision()`, a monotonic counter bumped whenever cohort types or weights actually change — effective reconciles, every life-cycle month, and every restore; money settling does not bump it) paired with the housing placements array identity from `allocationsView()` (replaced, never edited, on any placement change or restore). Neither key alone covers every path — placements can be replaced before the registry reconciles them, and households can be restored or reconciled alone with placements untouched — so both are checked; reading the revision is a plain counter read with no snapshot copy per lookup. The one derivation per change is a single sorted-cohort pass; trip generation (every 100 ticks) and per-trip traveler segmentation then read the cache. The cache is derived state only: it is not captured by the transaction checkpoint and not saved (the revision counter is not persisted either — a restored registry bumps it on restore), and a restored core recomputes it from the restored cohorts, so save/load continuation and checkpoint rollback are bit-identical. Loads from before Save V20 carry no cohorts at all — migration forms them at the legacy mix, so demand after such a load starts at the legacy multipliers, exactly as the formed households themselves start there; migration twins that start from the same migrated registry continue identically. Accepted limitation: a pre-V20 load therefore diverges from an uninterrupted run only through household-type-dependent travel — its demand restarts at legacy while the uninterrupted city's has drifted, and the pre-save drift is unrecoverable from the save. From a V20+ save cohorts persist and continuation never diverges. `tests/save-v6.test.ts` pins both halves. `travelDemandSnapshot()` exposes the cached per-home multipliers, car-available shares and reduced-mobility shares read-only; no kernel invariant is registered because nothing authoritative is added — the calibration identities are pinned by tests instead (see TESTING.md).

Calibration is the compatibility contract. Every rate is normalized per income band against the people-weighted rate of that band's legacy household mix (`residentShares`), multipliers are quantised to 1e-4 like the income mix, and cohorts are summed in canonical code-unit (building, band, type) order, so a home at the legacy mix derives a multiplier of exactly 1 (proven in the live core: exactly 1 from formation until the first life-cycle month runs on formed households), a band's car ownership over non-reduced travelers equals the legacy 55/85/95% exactly, and its reduced-mobility share equals the legacy 6% exactly. Homes absent from the demand map (no households housed there) take multiplier 1 exactly: they keep the legacy per-home weight basis and share the redistributed commute pool on equal terms with legacy-mix homes, and their traveler split is the legacy split bit for bit. Quantised segment shares need not sum to exactly 1 (within half a quantum per cohort); `MobilityScheduler.routeSegmentedTrip` normalises by the actual total share, so mode weights are exact regardless. The frozen V7 oracle — whose `tripTravelDemand` hook returns nothing and whose `travelerSegments` stay empty — is untouched, as are the prism projections (their hashes do not consume live-core trip demand).

What changes away from the legacy mix: commute weight leaves senior-only homes entirely (workers commute; the employed pool the labor market counted is redistributed among homes by their worker share, destination draws included so the trip RNG stream is unchanged), shopping weight scales by household type (families and single parents above the flat legacy rate for escort and school-run trips, seniors below), car availability varies by household type within each band, and reduced mobility follows age composition. Scope limits of this first slice: school trips ride the shopping purpose until education buildings can be trip destinations; `peopleSummary().vehicles` keeps the band-average formula; demographics driving housing, labor and service demand are still to come.

## Personhood P1 (derived; no save change)

P1 adds the derived integer person read model of the Personhood design (`docs/superpowers/specs/2026-12-15-personhood-design.md` §3/§5/§6.2/§8–§11; implementation plan `docs/superpowers/plans/2026-12-15-personhood-p1-derived-read-model.md`) — no new persisted state and no save version change (Personhood authority, planned for P2, would be new saved state). `HouseholdRegistry` remains the sole authority for residents: materializing changes no registered state, persists nothing, runs no kernel system, and is captured by no checkpoint — pinned by serialize-before/after deep-equality on the live core and in the Inspector. The frozen V7 oracle and every current consumer are untouched, and Prism hashes do not consume the read model.

The pure derivation lives in `PopulationSystem.ts` beside the registry: `planPersons` builds the citywide apportionment plan, `materialisePersons` materializes it citywide, `materialisePersonBucket` materializes one bucket window of the same plan (identical to the corresponding slice of a citywide pass at the same tick), and `validatePersonReadModel` checks a model at its materialisation tick. Rounding follows §6.2 exactly: the integer `population` is apportioned across allocation buckets `(buildingId|band|tenure)` plus unplaced buckets by largest remainder on ×10^6-quantised remainders (ties by bucket-key ordinal), so the citywide count equals the population exactly and each bucket stays within 1 of its float — never per-building independent rounding, which drifts. Within a housed bucket the integer is apportioned across cohort types by fractional people; within an unplaced bucket there are no cohorts, so derived households form from the band's `residentShares` mix with `homeBuildingId: null` (Q4: full persons). Within a cohort, people are apportioned to age groups, template-repaired (slots in age groups the type does not have move to its primary age, and a children-only result converts one child, so no household ever holds a child without an adult or a senior outside a senior household), then grouped adults-first (partners pair before children attach; families take 2 adults + up to 2 children, single parents 1 adult + up to 2, leftovers form the nearest smaller template and leftover children attach to the cohort's last household). A derived household's reported type is its actual composition. Household counts stay within ±1 of the fractional weight per cohort and by-age city totals within the number of cohorts of the float `summary().byAge` (§6.2's quantified bound — exact float equality is impossible for fractional membership such as the 1.5-child single-parent template, so the bound, not §5.3's shorthand, is what tests pin). Sequences are dense in canonical order (building, band `lower|middle|upper`, tenure `renter|owner`, `HOUSEHOLD_TYPES` order, household index, member slot adults→youth→seniors→children; unplaced after housed), giving `person:<seq>` / `household:<seq>` ids that double as the P2 store index.

Per-person attributes are stateless hash draws of `(rootSeed, seq, salt)` copying the `RandomStreamRegistry` FNV-1a/mix32 construction (`personHashU01`/`personHashInt` in `PopulationSystem.ts`; root seed is the core's public `seed`), so lazy and citywide materialisation agree regardless of read order and no stream is ever touched by a read. Exact age is drawn uniformly within the slot's age-group years (senior cap 94, `PERSONHOOD_RULES` in `src/data/economy.ts`) and folded into `birthTick = tick − ageYears×600 − draw×600`; age group is always re-derived from `birthTick` at the read tick, never stored beside it. Sex, education (band table; children `basic`) and display names (generated on read from the PR #72 16×16 pools in `PERSONHOOD_RULES.namePools`, never stored) are hash views. Status is likewise read-time: child `student`, senior `retired`, youth `student` with probability `youthStudentShare`, and the labour pool `employed` iff its hash draw is under the current employment rate — so a rate change rebuilds views, never people, and expected employed share tracks today's `labor × rate` only in expectation (status is rate-derived, not assigned; assignment is P3).

The live core caches the plan in `SimulationCoreBase` beside travel demand, keyed on the registry cohort revision plus the placements array identity (either key alone misses a path: placements restored before households reconcile, households restored alone), with bucket windows materialized lazily and view memos keyed on `(tick, rate rounded to 1e-4)`. One plan build is one registry snapshot plus one O(cohorts + buckets + households) pass — cohorts are grouped by building in a single sorted pass (`PersonPlan.diagnostics.cohortVisits` counts exactly the cohort count; see the Personhood P1 budget in `tests/kernel-performance-evidence.md`) — and a bucket window is O(people in bucket). Typed read getters return frozen views: `personsInBuilding(buildingId)`, `personAt(personId)`, `unplacedPersons()`, `personReadModel()` (citywide) and `personDiagnostics()` (cumulative `personsMaterialised`/`buildingsMaterialised`/`cacheBuilds` work counters; reading them builds nothing). A pre-sync core (housing uninitialized: no placements, unplaced or cohorts yet, as in hand-restored fixtures before the first tick) reads an empty plan instead of throwing, and rebuilds for real once housing syncs. No kernel invariant is registered in P1 (spec §8, travel-demand precedent: derived state, calibration identities pinned by tests); `validatePersonReadModel` ships pure and becomes P2's `persons-consistent` invariant then. The Inspector's residential section gains a read-only `Residents: N people` list (first 25 rows `name · age · lifeStage · status`, then `and N more`) after the households line, and `inspectPerson` renders the person card (age/life stage, household members, band/tenure, home or unplaced, education, status); unknown ids report instead of throwing. Known P1 limits, stated not fixed: household composition rounding (§5.3), status rate-derived rather than assigned (P3), names collide by pool size (Q1), and unplaced households are derived from the band mix rather than chosen (P2/Q4).

## Save V19

Save V19 is the complete Save V18 envelope plus `redevelopmentSafeguards`. `RedevelopmentSafeguards` (in `src/simulation/development/PropertyMarketSystem.ts`) runs inside the live `admitDevelopmentAwards` override, before planning. `displacementCheck` reads the replaced building's units, the open and affordable units elsewhere, the lower-income renter share and the protection policy from the live core. An award that fails a safeguard is cancelled with full recovery. When financing closes, `settle` pays relocation aid and buyouts through the property ledger and pays off the building's mortgages with `MortgageBook.payOffBuilding`. Cases are keyed by award id, like development projects. The transaction checkpoint captures the record.

## Save V18

Save V18 is the complete Save V17 envelope plus `planning`. `PlanningPipeline` (in `src/simulation/development/PropertyMarketSystem.ts`) runs inside the live `admitDevelopmentAwards` override, before financing. An award with no issued permit for its lot and building type files an application, or finds it still in review, and is cancelled with full recovery. A permitted award goes to `DevelopmentFinanceBook`, and the permit is used when financing closes. The `real-estate.registry` pass forgets approvals whose commitments are gone and sweeps expired permits every pass (50 ticks), even when no new award arrives. The transaction checkpoint captures the pipeline.

## Save V17

Save V17 is the complete Save V16 envelope plus `developmentFinance`. The legacy core passes each allocation's awards through the protected `admitDevelopmentAwards` hook before it starts construction. The frozen V7 oracle admits every award. The live core underwrites each award that passes the safeguards and planning gates in `DevelopmentFinanceBook` (in `src/simulation/development/PropertyMarketSystem.ts`) with a contractor and a lender, and cancels the rest with full capital recovery; an award with no matching opportunity or developer is cancelled before those gates, and projects already under way when a pre-V17 save loads finish without a pro forma. Projects are keyed by award id, because Save V7 re-projects commitment building ids onto legacy buildings. A project settles when its commitment leaves the developer market, in that tick (see Save V22 above); the `real-estate.registry` pass's reconcile sweep is only the safety net. The transaction checkpoint captures the book. Each registry pass also advances the book into the ledger: cash draws move between the lenders account and the developer, interest capitalizes into the developer's construction debt, and a closing project repays exactly the balances posted to it, so construction debt reconciles exactly with the book's posted cents. Since Save V22 those posted balances are themselves persisted per project; see Save V22 above. `DevelopmentFinanceBook.restore` also rejects aggregate forgeries no admission sequence can produce: overlapping projects whose crews exceed their contractor at any start tick, and summed loans past a lender's exposure limit.

## Save V16

Save V16 is the complete Save V15 envelope plus `mortgages`. `MortgageBook` (in `src/simulation/development/PropertyMarketSystem.ts`) lives on the live core. It runs in the `real-estate.registry` kernel pass after the property markets clear, which now return the cycle's home sales. Each pass services loans as one month of payments, pays off loans beyond each building's owner-occupied homes, and underwrites the new sales with `underwrite`, by the owner mix of income bands in the housing relocation snapshot. Loans move cents between the ledger's `lenders` and `households` accounts. Its restore rejects a payment below the first month's interest on principal, which would negative-amortize in service. The transaction checkpoint captures the book.

REA-03 residential refinances are direct MortgageBook commands: the live core rechecks owner occupancy and market appraisal, the book revalidates the advertised payoff against the same cent-rounded servicing rules, and the existing lender/household accounts exchange exactly matched payoff and funding. The resulting note uses the existing saved fields and checkpoint; there is no second mortgage registry or municipal posting. See [residential mortgage refinancing](REA03_MORTGAGE_REFINANCE.md).

## Save V15

Save V15 is the complete Save V14 envelope plus `propertyMarkets`. `PropertyMarkets` (in `src/simulation/development/PropertyMarketSystem.ts`) lives on the live core and clears in the `real-estate.registry` kernel pass, right after the registry posts transactions. The legacy core asks the protected `postedAskingRent` hook for each building's rent; the frozen V7 oracle returns the appraisal unchanged, and the live core applies the landlord's premium. Rent and home sales move cents from the ledger's `households` account to owners, so the ledger still balances. The transaction checkpoint captures the markets.

## Save V14

Save V14 is the complete Save V13 envelope plus `realEstate`. `RealEstateRegistry` (in `src/simulation/development/PropertyMarketSystem.ts`) lives on the live core. The kernel system `real-estate.registry` runs every 50 ticks after the Urban Fabric market pass. It registers parcel holders through `classifyOwner` and posts newly committed property transactions. The kernel invariant `real-estate-units-and-ledger` checks that every residential unit has exactly one state and that the ledger balances. `residentialUnitStock()` derives weighted units from housing allocations and tenure economics, cached per tick. The transaction checkpoint captures the registry.

## Save V27 (Phase 9.2 wastewater)

Save V27 is the complete Save V26 envelope plus the top-level `wastewater` field: per-facility pending-queue levels for every placed water facility, sorted by facility id and always emitted (`facilities: []` when none is placed). `WastewaterSystem` (in `src/simulation/utilities/UtilitySystem.ts`) is installed in the live `SimulationCore` only, beside `WaterSupplySystem`; `UtilitySystem` remains the owner of facility existence and placement, `WaterSupplySystem` remains the sole owner of delivered volumes, and the frozen V7 oracle is unchanged byte-for-byte (it has no wastewater system at all).

The pass runs as kernel system `wastewater` every 10 ticks, after `water-supply` in the same tick (and transitively after `legacy-v7-city`), so it always consumes that tick's freshest delivered volumes; before the first aligned pass after placement or load, inflow is 0. Per building, inflow is `floor(deliveredWater × 4/5)` in integer arithmetic (`WASTEWATER_RULES` in `src/data/utilities.ts`) — never demand, never production. Zones are the same cached road components as water supply; buildings join the adjacent component with the most treatment capacity (tie: lowest component id), and each placed water facility is its zone's treatment node with per-pass treatment capacity equal to the water catalogue capacity (150). Zone inflow is allocated treatment-first in facility-id order (round 1 fills treatment space net of queued backlog, round 2 fills queue space up to `treatmentCapacity + queueCapacity − pendingBefore`), so no facility queues wastewater while a sibling's treatment sits idle and no post-treatment queue can overflow by construction; zone inflow no facility can accept discharges untreated and is reported at zone level only, as `uncollectedUnits` (which equals `untreatedDischargeUnits` in 9.2 — there is no facility-level overflow term). Per facility, `pendingBefore + collected = treated + pendingAfter` exactly, with `pendingAfter` capped at the 150-unit queue (`queueCapacityPerFacility`) and an orphaned facility (road demolished) collecting and treating nothing with its queue frozen. Per-building collected units are largest-remainder apportioned over inflow (ties by building id); per-building treated units use FIFO attribution (treatment drains the backlog first, only treatment of this pass's inflow is attributed, apportioned the same way). All treated effluent is discharged in 9.2 (reuse share 0, deferred to Phase 10); untreated discharge is a reported pass output for Phase 10 only and has no effect on `utilitySnapshot`, gates, population or any ratio in this slice — the pass writes nothing into `utilitySnapshot`. Conservation in total: `inflow + Σ pendingBefore = treated + Σ pendingAfter + untreatedDischarge`. The live core registers the `wastewater-consistent` kernel invariant at the same 10-tick cadence; its pure check `validateWastewater` (in `UtilitySystem.ts`) throws on unknown, duplicate or missing pending records, out-of-bounds pending, inflow that is not the return flow of delivered water, collected/treated above inflow, treated above treatment capacity, row/snapshot pending disagreement, discharge differing from treated, or non-conserving totals. Pending queues ride the authoritative transaction checkpoint beside water storage, so a failed tick rolls queues back with the rest of the city. Newly placed and migrated facilities start with an empty queue (0 — no backlog is fabricated; there was no wastewater authority before 9.2), so a migrated surplus city whose queue stays empty continues tick-identically, and any forged `wastewater` field on a pre-V27 envelope is stripped. Snapshot reads are pure derivations that neither seed nor prune queues (the 9.1 review fix); seeding/pruning happens only inside the pass. The Inspector's water-facility card shows wastewater pending and collected/treated/discharged read-only through `wastewaterFacilityAt`. Product decisions D1–D8 are recorded in `docs/superpowers/plans/2026-12-15-phase9-2-wastewater.md`. See [SAVE_FORMAT.md](SAVE_FORMAT.md).

## Save V26 (Phase 9.1 water supply)

Save V26 is the complete Save V25 envelope plus the top-level `waterSupply` field: per-facility storage levels for every placed water facility, sorted by facility id and always emitted (`facilities: []` when none is placed). `WaterSupplySystem` (in `src/simulation/utilities/UtilitySystem.ts`) is installed in the live `SimulationCore` only, beside the household registry; `UtilitySystem` remains the owner of facility existence and placement, and the frozen V7 oracle is unchanged byte-for-byte. The system owns only storage levels keyed by facility id; newly placed and migrated facilities start full (150 units, `WATER_SUPPLY_RULES.storageCapacityPerFacility` in `src/data/utilities.ts`).

The pass runs as kernel system `water-supply` every 10 ticks, after `legacy-v7-city` in the same tick, so end-of-tick readers (HUD, Inspector, saves) see pass values, while consumers inside the legacy tick (the 50-tick demand and attractiveness evaluation) see the previous pass — a documented one-pass lag, deterministic like every other after-legacy system. Per pass, each connected water facility produces up to its catalogue capacity of 150, subject to mapped intake limits below (an orphaned facility produces 0 and its storage freezes) into `available = storageBefore + production`. Distribution zones are today's road components, cached by `(roads.geometryRevision, utilities.facilityRevision)` — both monotonic across restores — and buildings join the adjacent component with the most effective production (tie: lowest component id). Each zone delivers `min(zoneDemand, Σ available)`, apportioned to buildings by largest remainder in integers (ties by building id), drawn from facilities in id order; `storageAfter = min(150, available − drawn)` and the excess spills. Conservation is exact per facility and in total: `storageBefore + production = drawn + storageAfter + spilled`. The pass writes the water half of `utilitySnapshot` (production, demand, served, unserved, service ratio and per-building water ratios, keeping the legacy tick's power ratios), so every existing consumer works unchanged; demand remains the legacy per-building `waterDemand` in this slice. The live core registers the `water-supply-consistent` kernel invariant at the same 10-tick cadence; its pure check `validateWaterSupply` (in `UtilitySystem.ts`) throws on unknown, duplicate or missing storage records, out-of-bounds storage, non-conserving pass totals, delivered above demand, or delivery to a building with no supplying zone. Storage rides the authoritative transaction checkpoint beside `utilities` and `utilitySnapshot`, so a failed tick rolls storage and ratios back together. Pre-V26 saves migrate with full storage (a surplus city continues tick-identically; a deficit city gains one documented buffer discharge) and any forged `waterSupply` field on a pre-V26 envelope is stripped. The Inspector's utility facility card shows storage, production, delivered, spilled and zone demand read-only through `waterSupplyFacilityAt`. Power and landfill keep the legacy lumped evaluation in this slice. See [SAVE_FORMAT.md](SAVE_FORMAT.md).
### UTL-03 mapped water intakes and lift

The existing `WaterSupplySystem` derives intakes from the immutable physical
terrain and hydrology already stored in a generated world. Within four
Manhattan cells of a works, it prefers mapped lakes and rivers to drainage
channel endpoints, excluding salt coast. Within each class a higher effective
yield wins, then distance, then row-major position. Inland sites without
mapped freshwater and legacy terrain retain the previous rated output.
The contributing-area proxy is `floor(10 × sqrt(contributing cells))`, capped
at 150 units per pass at each intake. Lift reduces pump capacity linearly from
full at 8 m to zero at 48 m. Works with the same intake share its budget in
stable facility ID order even if on separate road components. Existing
storage can deliver water when a connected pump is shut off or out of source
capacity, but disconnected works cannot produce, deliver or drain storage.

The kernel checks the intake budget and integer conservation before
committing the tick. Results feed primary allocation, alternate frontages
and wastewater return. City →
Utilities shows produced versus installed rated capacity and counts mapped,
legacy-rated and offline works. The save envelope is unchanged: only storage
and pre-existing geography are persisted, so the same intake is rederived
after load. This bounded model does not simulate weather/drought, catchment-
wide extraction, drinking-water quality, or pipe pressure.


## Save V13

Save V13 is the complete Save V12 envelope plus `firmAccounts`. `FirmAccountsSystem` (in `src/simulation/economy/EconomyScheduler.ts`) is installed into the shared `EconomyScheduler` with `setAccountsPolicy`, in the live `SimulationCore` only, so the frozen V7 oracle is unchanged. Each lifecycle cycle it settles a firm's accruals as double-entry transfers in integer cents, before the business lifecycle evaluates the firm, and it can force an insolvent firm to close. The kernel transaction checkpoint captures the accounts and, since the 6R audit follow-ups, the derived skilled-labor clearing/per-firm views and supplier-choice views (`snapshotDerived`/`restoreDerived` on both systems), so a failed tick restores those display views to their pre-tick state instead of leaving the failed tick's clearing in place; neither derived view is persisted in a save. `SkilledLaborMarket` (in `src/simulation/economy/LaborMarketSystem.ts`) is installed with `setLaborPolicy`, also in the live core only. It clears labor by skill tier and commuting range from housing allocations and building positions, so it keeps no saved state. Hires are counted in both tier axes — jobs filled by job tier and workers employed by worker tier — so idle-by-skill (supply minus worker-tier employed) is never negative and feeds entrepreneurship consistently. Firm-account restore validates the whole snapshot (including written-off debt and insolvency counters, and non-negative cash, which settlement guarantees) before committing anything, and the account binding is checked in both directions: every account belongs to an active firm and every active firm holds an account. The live core registers the `economy-accounts-consistent` kernel invariant every `ECONOMY_CADENCE.lifecycle` ticks (derived from that constant so it cannot diverge from settlement; after that tick's settlement and production clearing have refreshed accounts and labor); its pure check `validateEconomyAccounts` in `EconomyScheduler.ts`, assembled from the firms list, the firm-accounts snapshot and the latest skilled-labor clearing, throws when the ledger does not balance to zero, an operating/distressed firm does not hold exactly one account in a sector fitting its archetype (or an account has no operating/distressed firm), cash or debt is not a non-negative integer cent amount, a firm's job capacity leaves its 0.5×–2× archetype band or its filled jobs exceed its capacity, or the latest labor clearing has worker-tier employed above supply (idle would be negative) or job-tier filled above jobs in any tier. The labor checks are internal to the clearing snapshot, so a clearing stays valid between production ticks. Against a clearing made that same tick (`labor.tick` equals the check tick, guaranteed at the lifecycle cadence where production runs after formation/settlement in the same tick) it additionally throws when job-tier demand differs from the active firms' summed capacities split by account sector, or total filled jobs differ from summed `filledJobs`; a stale clearing is exempt from those two cross-checks only, because firms can legitimately change between clearings outside a tick (a bulldoze winds a firm up synchronously). Every firm closure path — eligible-building sync, building removal and lifecycle evaluation — winds the firm up through the same `EconomyScheduler` helper, which closes its account through the accounts policy before cleaning up freight, inventories and accruals; only a firm that had opened counts as a business closure. In genuine play the sync never closes a firm on its own (both building-removal paths call `removeBuilding` first, `paintZone` cannot rezone an occupied cell, and a V1 building never leaves `occupied` except by removal), so its wind-up is defensive. `EntrepreneurshipSystem` (`setEntrepreneurshipPolicy`) scores forming firms and picks their sector. `SupplierChoiceSystem` (`setSupplierPolicy`) ranks suppliers by delivered cost. Firm accounts return the new job capacity when a firm expands or contracts. All of these are live only. Loading V12 or older opens zero-balance accounts in the sector catalogue of `src/data/economy.ts`. See [SAVE_FORMAT.md](SAVE_FORMAT.md).

### Live inventory spoilage (ECO-03)

`InventorySystem` remains the only stock owner. At the start of a positive economy production tick, before this scheduler moves or returns freight, live `EconomyScheduler` subtracts a bounded fraction of unreserved consumer goods held by each operating or distressed retailer or wholesaler. Existing policy installation keeps the frozen legacy replay unchanged. Receipts, new production, and cargo returned by the scheduler later in this tick wait until the next interval. Spoilage posts no sale, freight, or cash event. The existing authoritative inventory checkpoint captures the new on-hand amount and restores it on failed ticks. The Economy drawer derives the projected stock loss without maintaining another inventory or storing a spoilage ledger. See [the player and model notes](ECO03_STOCK_SPOILAGE.md).

## Save V12

Current persistence is save format 2, which holds the V34 city data described above, with persons and households in place of groups of residents. See [SAVE_FORMAT.md](SAVE_FORMAT.md).

Save V12 is the complete Save V11 envelope plus `transitFleet`: transit depots, owned vehicle units, the timetable slot of every running vehicle, and per-line schedule adherence. `TransitFleetSystem` (in `src/simulation/transit/TransitOperationsSystem.ts`) is installed into `TransitOperationsSystem` with `setFleetPolicy`, in the live `SimulationCore` only. It replaces headway dispatch with timetabled dispatch from depot-stored units. It also supplies the stop hook that `TransitVehicleSystem` calls after boarding, for arrival lateness, bunching and holding. Depots occupy their cell through the `extraOccupantAt` hook on the legacy core, which the frozen V7 oracle leaves empty. The kernel transaction checkpoint captures the fleet. Loading V11 or older hands existing fleets to the contract operator. The dispatch ledger in `TransitOperationsSystem` is exactly its persisted shape — there is no hidden in-memory enable flag. `TransitNetworkSystem` owns each line's `enabled` flag and fires `onEnabledChange` synchronously on every actual transition (through `setEnabled`, or through `removeStop` dropping a line below two stops); the core's listener applies `TransitOperationsSystem.applyEnabledTransition(lineId, enabled, clock.tick + 1)` in the same call, so enabling re-anchors `nextDispatchTick` to the next tick that will run and drops pending timetable slots, and disabling drops pending slots. A save taken right after a toggle therefore persists a self-consistent ledger and continues identically after load. Restore never fires the listener: a pre-fix save whose ledger still names a stale tick loads unchanged and keeps materialising backlog slots from it, exactly as restore did before. Changing a line's stop list settles in the same call, through `TransitNetworkSystem.onStopRemoved` for outright deletion (fired after every line is updated, so a save taken between ticks never references the removed stop) and through `onLineStopsChange` for `setLineStops` rewrites — the player's remove-stop-from-line, set-route, and append-stop commands all reach the network that way (road and building demolition never delete stops: a road that is a stop's sole frontage cannot be demolished, and there is no line-deletion API); restore never fires either listener. The shared settle (`TransitOperationsSystem.settleAfterStopRemoval` / `settleAfterLineStopsChange`, over per-line before/after stop transitions) re-bases every vehicle's `stopIndex` by stop id onto the new list — a moving vehicle keeps travelling only when its origin and destination remain adjacent in the same direction, and otherwise (destination dropped in either direction, origin dropped, or a reorder broke adjacency) settles dwelling at its destination stop by id, or at the following surviving stop when the destination itself was dropped, with segment edges and running ticks cleared — re-targets onboard alighting stops to the next remaining stop in the direction of travel and transfer legs to the nearest remaining stop on their line (truncating a leg whose line has no viable stop), fails vehicles dwelling at a stop the line no longer serves and every vehicle on a line dropping below two stops through the existing requeue/refund path — every rider whose alighting stop is the recovery stop alights there instead of requeueing onto a degenerate same-stop leg — strands cohorts queued elsewhere whose leg cannot be re-targeted, strands every cohort queued on a line the change drops below two stops, and drops cohorts queued at a dropped stop as stranded (no fare was charged for a waiting cohort, so no refund; the weight is accounted in the schedule `leftBehindWeight` counter); an onboard cohort dropped because its line has no stop left to re-target to is refunded its paid fare (`fare_refunded`, never counted as a failed run) so boardings and fare revenue never keep a trip that did not travel. Rider references are by stop id throughout: a reorder keeps references to still-served stops unchanged (a cohort's direction key is not rewritten, so an inverted direction may simply wait), and only stopIndex and segment adjacency are re-based. The settle is atomic across vehicles, queues, operations (including fare baselines) and fleet — a throw in either phase restores all of them — and because the transaction checkpoint also captures the network, a settle that throws out of the removal/rewrite call rolls back with the checkpoint. Only existing persisted shapes are mutated, so no save version changes. The standalone no-fleet ledger (no toggle wiring) keeps one narrow derivation: a never-dispatched ledger whose first slot is already past re-anchors at its first enabled step instead of replaying slots from tick zero. Disabling a line freezes its parked fleet rather than deleting it: `TransitFleetSystem.prepare` keeps a disabled line's `ready`/`awaiting_bay` units parked with identity and condition preserved (no bay starts, no procurement, no condition reset), while a unit already in maintenance finishes and returns ready at condition 100, and a unit released from a run failing on the disabled line returns to the parked fleet. Two retirement paths still apply to disabled lines: lowering the fleet limit retires surplus idle units newest-first (limit 0 frees them all), and an enabled line short of depot storage evicts the oldest idle disabled-line unit in a mode-compatible depot (in `compareTransitIds` order) before falling back to a contract unit, so a parked fleet never starves live service. Only a missing line, a mode change, or a missing depot orphans a unit (audit F2). See [SAVE_FORMAT.md](SAVE_FORMAT.md).

The live core registers the `transit-consistent` kernel invariant in `SimulationCoreBase.ts` every 10 ticks (`TRANSIT_INVARIANT_INTERVAL_TICKS`). Its check is the pure snapshot validator `validateTransitConsistency` in `TransitOperationsSystem.ts`, assembled from the transit network snapshot, the fleet snapshot, the operations ledger snapshot, the vehicle and passenger-queue snapshots, and the operations system's in-memory fare baselines. It throws when a unit, run, queue cohort or vehicle references a missing line, stop or depot; when units, runs and vehicles do not bind bijectively (a running vehicle without a fleet unit, or an in-service unit whose vehicle is gone, both fail); when a depot stores more units than its storage capacity, keeps more units in maintenance than it has bays, or the contract operator exceeds its capacity; when a unit's mode disagrees with its line, a ready unit sits below the dispatch condition, or schedule counters are fractional or inconsistent (`onTimeArrivals > arrivals`, `missedSlots > scheduledRuns`, `bunchedArrivals > arrivals`); when a passenger cohort appears twice across queues and vehicles or stops referencing a missing stop or line (including transfer legs); when a line's completed plus onboard passenger weight exceeds its boarded weight — surplus boarded weight has alighted into a planned transfer leg, the only other exit from a vehicle, and cannot be separated per line from snapshots, so that direction is deliberately not bounded; when the fare ledger is negative or differs from `boardings x fare` since the line's fare baseline beyond a 1e-6 relative tolerance; or when `nextUnitId`, `nextDepotId` or `nextVehicleId` would reuse a live id. Passenger conservation is residual-relative when the line has a passenger baseline: `boardings - completed - onboard` may not drop below its baseline value (boarding, completion and refunds preserve the residual; only a transfer alighting raises it), falling back to the absolute completed-plus-onboard-versus-boarded check without one — so a migrated ledger that legitimately starts with riders onboard against zero boardings is accounted from its baseline, established at the first operations step after restore, instead of failing. Fare and passenger baselines are in-memory only and absent from the persisted operations state: past boardings were charged at the fare then in effect, so a fare change re-baselines the ledger at the next operations step instead of repricing trips already taken, a failed run's refund of a pre-baseline boarding adjusts the fare baseline by the amount actually removed from the (possibly clamped) ledger, and a restore clears baselines for the next step to re-establish from the restored ledger — so no save version changed and save/load/continue is unaffected. The operations snapshot likewise carries no invented active-vehicle count: only `snapshotLineWithVehicles`, which is handed the live vehicles, reports one. `LegacySimulationCore` does not register the invariant.

Traveler choice (5R.2) works through the `travelerSegments` hook on the mobility context. The live core splits each trip by the income bands that `HousingRelocationSystem` houses at its origin, by car access and into a reduced-mobility share — refined by Phase 8 (see "Phase 8 travel demand" above) so the split follows the household types housed at the origin, with the 5R.2 split reproduced exactly at the legacy mix and where no households exist. `MobilityScheduler` ranks car, transit, walking and cycling for each segment, then sums the choices per mode. The frozen V7 oracle returns no segments and keeps its binary car-or-transit choice. The income mix is summed in canonical order and rounded to 1e-4, so float noise in migrated housing state cannot change a choice.

## Live transit transfer window and dispatch inspection (MOB-06)

For live, fleet-backed transit, `TransitVehicleSystem` resolves every new stop arrival before boarding any vehicle that tick. The passenger queue remains the sole waiting-cohort owner and retains its line/direction FIFO order. Serviced vehicles continue taking passengers through their existing mode-specific dwell and headway hold. The last boarding happens on the departure tick, before movement and after all stop arrivals that tick. Arrivals serviced after that point stay in their original waiting queue. The open window does not add any new hold, reserve seats, or change the timetable or route. Each boarding event debits one leg's fare against its boarded weight; on a failed run the existing refund/requeue path still settles it. The fleet counts capacity left behind once at departure, not on each door-open tick. The original no-fleet path still boards only on its initial service tick.

The stop Inspector reads the live vehicle's serviced dwell and direction. The line and depot Inspectors read the original next slot, oldest pending slot, presently dispatch-ready unit count and limiting condition from `TransitOperationsSystem` and `TransitFleetSystem`. The depot uses whole-line availability (its other depots and contract operator included); these are scheduled times and present availability, not estimated lateness or arrival times. This uses existing vehicle/queue/ledger fields, writes no additional persisted state, and needs no save migration. Player-configurable cross-line holds, timetable optimization, and crew dispatch are separate future work.

## Save V11

Save V11 is the complete Save V10 envelope plus `civicInstitutions`: the staff, building condition and fleet condition of every service facility, and the tick of the last shift. Loading V10 or older seeds every placed facility fully staffed. See [SAVE_FORMAT.md](SAVE_FORMAT.md).

`CivicInstitutionSystem` (in `src/simulation/services/ServiceFacilitySystem.ts`) is installed into `ServiceFacilitySystem` as its operations model, in the live `SimulationCore` only. Effective staffing, capacity, vehicles in service and department effectiveness (which sets dispatch turnaround) then come from institutional state instead of the funding formula. It also sets the 4R.4 dispatch chain through `ServiceVehicleSystem.setOperationsPolicy` (scene service and recovery times) and `ServiceDispatchSystem.setTriage` (severity-first dispatch), and the 4R.5 waste chain through `WasteCollectionSystem.setLogisticsPolicy` (per-facility queues, landfill volume, recycling residue and transfer hauls). The kernel transaction checkpoint captures civic institution and Transportation 3R state, so a failed tick rolls them back with the rest of the city. It advances once per 25-tick shift, after transportation routing is prepared. Derived views are cached until a shift, a restore or a facility placement changes them. `LegacySimulationCore`, the frozen V7 oracle, keeps funding-only services.

The live core registers the `civic-institutions-consistent` kernel invariant in `SimulationCoreBase.ts` at the same 25-tick shift cadence. Its check is the pure snapshot validator `validateCivicInstitutions` in `ServiceFacilitySystem.ts`, assembled from the facilities list, the institution snapshot and its derived views, service vehicles and jobs, and per-school enrollment. It throws when a facility has no institution record or view, has duplicates, or a record, view, vehicle, job or queue entry references an unknown facility; when staff is not a non-negative integer or a building/fleet condition falls outside 0..100; when vehicles in service exceed what the staff can crew; when one vehicle is booked on two active jobs, or a vehicle/job assignment references a missing record; when a waste depot's landfill used exceeds 150,000; or when school enrollment references a non-school facility, duplicates a facility, or is negative. It deliberately does not bound occupied beds by staffed beds — admitted patients stay until their release tick after staffing drops, and overstaffing can raise staffed beds above the physical bed count — nor enrollment by the current classroom count, because enrollment comes from the last education evaluation, which can precede a shift that removes a classroom. `LegacySimulationCore` does not register it.

## Service districts (CIV-02)

`WorldFoundation` remains the authority on district geometry. The live core supplies cell-centre district lookups to `deriveServiceDistrictReports` in `ServiceAccessibilitySystem.ts`. It combines current civic facility staffing and capacity, the latest per-building service pass, and only active dispatch jobs. The read model walks occupied buildings and facilities in stable ID order and never creates a second service ledger. Local and cross-district counts use actual facility assignments; measuring demand and access does not dispatch a job or reserve a capacity slot. The scorecard runs only on opening or refreshing the Inspector disclosure and stores no new authoritative or saved state. See [Service district planning](CIV02_SERVICE_DISTRICTS.md).

## Municipal bonds (GOV-02)

`Bonds` in `engine/prism/city/src/bonds.rs` is the only authority on what the city owes. The monthly settlement in `budget.rs` lets it charge the lenders' part, and `Treasury` moves the cash. The limit and the rate of a new bond are worked out from the last settlement and are not stored. A lower rate for an old bond is worked out in the same way, and `Bonds` changes it; see [Lower rates for old bonds](GOV02_REFINANCING.md). See [Municipal bonds](GOV02_BONDS.md).

## Grants from the region (GOV-03)

`Grants` in `engine/prism/city/src/grants.rs` is the only authority on what the region offers, what the mayor accepted and what the city owes the region. It reviews that each month. How the city does is asked each time from the owners of work, services, healthcare and parks, and not stored. `Treasury` moves the cash. See [Grants](GOV03_GRANTS.md).

## Parks (PUB-01)

`Parks` in `engine/prism/city/src/parks.rs` is the only authority on where parks are. Who walks to them and what they are worth is derived each time from the parks, the streets, the residents and the share of the bills that is paid. Land prices, homes and the monthly settlement read that; nothing else writes to it. See [Parks](PUB01_PARKS.md).

## Hotels and visitors (TOU-01)

`Hotels` in `engine/prism/city/src/hotels.rs` is the only authority on where hotels are, how many guests they have and the room tax they owe. How many visitors want to come is derived each time from shops, parks, residents, utilities and how well people get around. `city/src/city/visitors.rs` does that and hands their cars to `Traffic`. The economy gets one factor for what guests buy, and the monthly settlement takes the tax. Visitors are never part of the population or its households. See [Hotels and visitors](TOU01_HOTELS.md).

## Festivals (TOU-03)

`Festivals` in `engine/prism/city/src/festivals.rs` is the only authority on which festival is planned and how the last one went. Who wants to come is derived from residents, guests of hotels, the price and the room in the park. `Travel` sends them out in its usual round and returns how many find a way; the city then credits the tickets to `Treasury`. `Interest` reads the festival to bring more visitors to hotels. See [Festivals in parks](TOU03_FESTIVALS.md).

## The stadium (TOU-02)

`Stadium` in `engine/prism/city/src/stadium.rs` is the only authority on where the stadium is, what a ticket costs and how its last five matches went. A city has at most one. Who wants to come is derived from residents, guests of hotels, the price and those results. `Travel` has a list of events in a round, each with those who go there, and returns how many find a way to each: a festival and a match can be at the same time. The city credits the tickets to `Treasury`, and the monthly settlement takes the upkeep with that of services. `Interest` reads the next match to bring more visitors to hotels. See [The stadium](TOU02_STADIUM.md).

## The college (EDU-02)

`Training` in `engine/prism/city/src/college.rs` is the only authority on where the college is, what it teaches and for how many, how many students came the last time and how many graduates work. A city has at most one college. Who wants to come is derived from residents and graduates. `Travel` has classes as one more event in a round, and returns how many find a way. `Economy` reads the graduates: its labor market counts them as workers with the next higher skill, and firms get more done with the staff they have. It alone decides who gets which job. The monthly settlement takes the upkeep with that of services. See [The college](EDU02_COLLEGE.md).

## Public libraries (LIF-01)

`Libraries` in `engine/prism/city/src/libraries.rs` is the only authority on where libraries are, how long each is open and how many people wanted to come and did the last time. Which homes use which library, and what it is worth to them, is derived from that, the streets and the share of its bills that the city pays. `Travel` has a visit to each library as one more event in a round, and returns how many find a way. The conditions of a lot read what the library is worth, beside parks. `Economy` counts the staff with that of the city, and the monthly settlement takes the cost with that of services. See [Public libraries](LIF01_LIBRARIES.md).

## Petitions (POL-04)

`Petitions` in `engine/prism/city/src/petitions.rs` is the only authority on the open petition and on how those since the last election ended. What residents ask for is derived each time from public opinion, which stays derived and unsaved. The count of votes reads how petitions ended, and `Elections` still owns the results. After each election the city makes `Petitions` forget the old ones. See [Petitions](POL04_PETITIONS.md).

## Protests (POL-05)

`Protests` in `engine/prism/city/src/protests.rs` is the only authority on how long districts have been angry, on the march, on talks and on how earlier marches ended. Each month, right after petitions, it reads public opinion, which stays derived and unsaved, and whether a promise was broken in that month. `Obstructions` closes and opens the street like any other. The count of votes reads the swing of petitions and marches together, by district. See [Protests](POL05_PROTESTS.md).

## Fire prevention (CIV-03)

Fire risk is a derived read model owned by `ServiceDemandSystem` (in `src/simulation/services/ServiceDemandSystem.ts`), because that system owns the fire-load inputs it is derived from. `assessFireRisk` scores one building 0..1 from existing authoritative state only: zone/use (weight 0.35; zone base blended with the building definition's `riskWeight`), residential occupancy (0.20, the same occupancy factor the fire load uses; non-residential use intensity rides the zone/use term), building age (0.20, saturating at 40 years on the life-cycle calendar of 50-tick months, 600 ticks/year — not the development-finance amortization convention), unresolved fire severity (0.15, saturating at 1), and fire-access gap (0.10). Bands are low below 0.30, moderate below 0.55, high from 0.55, and every assessment names its factor contributions in descending order. `assessFireRisks` derives the citywide map for occupied buildings in code-unit id order; `rankFireInspectionPriorities` is the prevention queue — score descending, ties by building id in code-unit order — with no persisted inspection state.

The live `SimulationCore` overrides the `fireRiskAssessmentsForGeneration` hook to derive assessments from the same inputs as the fire load (prior-pass fire access included) and pass them to `IncidentSystem.generateFromDemand`; the frozen V7 oracle returns none and keeps the historical fire chance tick-for-tick, which scales only the fire chance by `fireRiskChanceMultiplier`: 0.5x at score 0, neutral at score 1/3, 2x at score 1, under the existing 0.4 chance cap. A building with no assessment keeps the historical chance exactly, and police/medical chances and the seeded draw order are unchanged. `LegacySimulationCore.fireRiskAt` and `fireInspectionPriorities` recompute the same derivation on read from current state (latest fire access, active fire incidents) for presentation; the building Inspector shows band, score, age, and the top contributing factors read-only. Nothing is persisted: assessments enter no save version, no checkpoint, and not the service-demand snapshot (which legacy saves spread), so there is no migration. Mutual aid remains the unimplemented remainder of CIV-03.

## Save V10 (Transportation 3R layer)

Save V10 is the complete Save V9 envelope plus `transportation3R`, which holds intersection control, dynamic-routing state, road incidents (including generated crashes) and parking facilities and reservations. The 3R network itself is rebuilt from the persisted roads on load, stale persisted references are pruned or ended as history during that restore, and the remaining persisted 3R references are validated against that projection. See [SAVE_FORMAT.md](SAVE_FORMAT.md).

`Transportation3RRuntime` (in `src/simulation/transportation/TransportNetworkStore.ts`) is the transportation authority of the live `SimulationCore`. It refreshes the lane-level network, runs the parking lifecycle and crash generation before routing each tick, and serves routes through movement-aware dynamic routing. `LegacySimulationCore`, the frozen V7 oracle, keeps the legacy transportation path.

Signal timing (3R, Save V24) is owned by `IntersectionControlSystem` (`src/simulation/traffic/IntersectionSystem.ts`) as per-junction overrides beside the control overrides, independent of them: a warrant-signal junction may carry timing with no control entry, and timing stored on a stop-controlled junction is inert because the stop early-exit precedes phase math. The effective timing defaults to the original fixed cycle (80 ticks, splits 30/10/30/10, offset 0), so default behaviour is unchanged tick-for-tick. No phase index is ever stored: `movementPermission` derives the phase from the tick, the effective timing's offset and cycle, and the four durations. `setSignalTiming` validates before committing (safe integers, cycle at least 4, every duration at least 1, durations summing exactly to the cycle, `0 <= offset < cycle`) and copies the timing; `Transportation3RRuntime.setJunctionSignalTiming`/`junctionSignalTimingAt` apply the same three-or-more-roads guard as the stop/signal switch and report rejections as `{ ok: false, reason }`, and `SimulationCore.setIntersectionSignalTiming`/`signalTimingAt` are the typed core command and read API. Overrides persist inside the intersections snapshot as `signalTimings`, omitted entirely when no junction carries one (so default snapshots and Prism hashes stay byte-identical), are purged when a junction vanishes on reconfigure, are carried through the legacy movement-aware adapter restore instead of being rebuilt away, and are covered by the authoritative transaction checkpoint through that same snapshot. The Inspector shows the effective timing for signal junctions and edits it in place: `renderSignalTimingEditor` renders cycle, the four phase durations and offset (plus apply/reset) only for the inspected signal junction, `GameApp` binds those controls to `applySignalTimingDraft`/`resetSignalTimingDraft` in `src/ui/Inspector.ts`, and those helpers post only the typed `SignalTiming | null` core command (reset posts `null`), flashing the core `reason` on rejection — presentation never validates or stores timing itself.

Curb regulation (3R, Save V25) is owned by `ParkingAuthoritySystem` (`src/simulation/transportation/TransportNetworkStore.ts`) as per-segment overrides beside the meter rate: a street segment is one inspected road cell — the stretch of street whose cells buildings front, which is exactly how curb spaces are derived today (two per frontage cell). `deriveParkingFacilities` groups a building's frontage cells by effective regulation (the segment's override where set, otherwise the building's derived default: retail and non-low commercial metered, high residential permit-priced, industrial time-limited, other residential/commercial free), pricing metered and permit curb from the existing table scaled by `parking.meterRateMultiplier` and leaving the rest free; uniform frontage keeps the single historical `inv:curb:<building>` facility, mixed frontage emits one facility per regulation group (`inv:curb:<building>#<regulation>`), and `no-parking` already excludes a facility from legal parking in `destinationState`/`reserve`, so overrides change mode choice and prices only through the existing parking model. `setCurbRegulationOverride` validates the segment id and the regulation enum before committing; `Transportation3RRuntime.setCurbRegulationAt`/`curbRegulationOverrideAt` reject unknown cells and arterials (which carry no curb spaces), and `SimulationCore.setCurbRegulationAt`/`curbRegulationOverrideAt` are the typed core command and read API — the command syncs the managed inventory immediately, like the meter-rate command. Overrides persist inside the parking snapshot as `curbRegulationOverrides`, omitted entirely when no segment carries one (so default snapshots stay byte-identical), are purged on a network rebuild when their segment vanishes or becomes arterial, and are covered by the authoritative transaction checkpoint through that same snapshot. The Inspector shows a set regulation on a road segment and edits it in place: `renderCurbRegulationEditor` renders a regulation select (derived default, free, metered, permit, no parking, time-limited, loading) for parking-legal segments only, `GameApp` binds those controls to `applyCurbRegulationDraft`/`resetCurbRegulationDraft` in `src/ui/Inspector.ts`, and those helpers post only the typed `CurbRegulation | null` core command (the empty draft and reset post `null`), flashing the core `reason` on rejection — presentation never validates or stores regulation itself.

Player-set directional left restrictions (TRN-02) belong to Transportation3RRuntime. Its live road projection removes only the private-car permission bit for a stored left-turn movement. Movement service rights and signal timing are unchanged, so already-routed traffic drains normally. Topology revisions invalidate routing caches, deleted turns are pruned, and the authoritative checkpoint and Save V32 store the same sorted restriction IDs. The road inspector is a command client, not a second rules database. See [directional turn restrictions](TRN02_TURN_RESTRICTIONS.md).

Temporary partial work zones (TRN-06) use the existing incident snapshot and cost epoch, rather than adding a new road layer. The road inspector can start and clear them, and road topology reconciliation removes them immediately from demolished links. See [temporary road works](TRN06_TEMPORARY_ROAD_WORKS.md).

Loading-only curb logistics (TRN-05) uses existing parking reservations for receiving bays. Private destination capacity and reservation both exclude loading bays; active holders are not evicted. The live economy resolves a firm to its building and asks ParkingAuthoritySystem for final-edge bay capacity. Freight waiting retains road load and progress, and ordinary receiving remains a bounded fallback. Existing checkpoint and save records cover progress and bay expiry; the frozen legacy core does not install the policy. See [loading curbs](TRN05_LOADING_CURBS.md).

Crash response (3R.7, Save V23) is owned at creation time by `SimulationCoreBase.dispatchCrashResponse`: for a crash requiring police or medical response it anchors the incident to the nearest occupied building at any distance — the building only carries the incident record, so its distance from the crash never decides whether the crash is answered — and records the explicit roadway target (`crashId`, `segmentId`, `anchorNodeId` and `laneIds`) on both the `IncidentSystem` incident and the `ServiceDispatchSystem` job it spawns. A crash is never silently dropped: when no occupied building exists anywhere or the segment has no anchor in the current network, `IncidentSystem.recordUnansweredCrashResponse` records a failed outcome in the existing persisted outcomes list instead of creating an incident; when no station, vehicle or route can take the job, `assignWaiting` leaves it `waiting` and retries it on the 10-tick service-loop cadence (`evaluateServiceLoop`) — a bounded wait: at most `min(6, 1 + floor(segments/40))` crashes are active at once, and the incident resolves as failed when the pruned crash record cancels the job (its duration plus the 300-tick crash history; below). `ServiceDispatchSystem.assignWaiting` reads the job's `roadwayTarget` field directly: targeted jobs travel to the anchor node (facility choice and response time use travel distance to the roadway), and jobs without a target travel to the target building's road access nodes. No system re-derives which crash an incident belongs to from ticks, kinds, severities or buildings. When the responder arrives, `afterServiceVehicleEvents` shortens the transportation crash to arrival plus its scene service time (`TransportationIncidentSystem.shortenIncident`); when the crash segment vanishes in a network rebuild (a demolished road, whose incidents the rebuild ends) or its crash record is pruned while a job is still live, `reconcileCrashResponses` cancels the job (`ServiceDispatchSystem.cancelJob`) and recalls its vehicle home (`ServiceVehicleSystem.recallToHome`), and the service incident then resolves as failed. A road built or demolished through the public API settles the same cancellation synchronously in that call (`settleCrashResponsesAfterRoadChange`: refresh, cancel, recall, and resolve each linked incident in sorted job order), so a save taken between ticks never holds an active targeted pair whose crash or anchor is gone. The same settle then repairs every service vehicle's routes that name a demolished edge (`ServiceVehicleSystem.repairRoutesAfterRoadChange`, sorted by vehicle id; an outbound vehicle whose destination is now unreachable fails its leg — its targeted job is cancelled and its incident resolved, never a teleport arrival — while returning responders keep their serviced call) and settles dynamic routing costs for the rebuilt topology, so no service-vehicle save can name a demolished edge and save -> load -> continue stays bit-identical for service vehicles. The same settle also settles every other vehicle kind that names road edges, in sorted vehicle order, so a save taken between a demolition and the next tick can name no demolished edge for any of them: legacy traffic vehicles (`TrafficSystem.repairRoutesAfterRoadChange`) fail with the outcome the next tick's traffic step would record (at `clock.tick + 1`, since the road change happens between ticks) when their remaining route or queued node names a demolished edge, and prune only traversed edges when a road behind them was demolished; surface transit runs (`TransitOperationsSystem.repairRoutesAfterRoadChange` over `TransitVehicleSystem`) fail exactly as their step would — passengers requeued, failed run counted, fleet unit released — with the same traversed-prefix prune; and freight vehicles (`EconomyScheduler.repairRoutesAfterRoadChange` over `FreightVehicleSystem`) emit the `needs-replan`/`failed` event their economy step would emit on reaching the demolished edge, applied as step events are (cargo cancelled, order waiting for redispatch), likewise pruning traversed-only prefixes. This closes the pre-existing gap in which bulldozing a road under traffic, transit or freight and saving before the next tick failed to load on stale edge ids, and changes no simulation outcome beyond the timing of the repair. The target rides the existing incident/job snapshots in the authoritative transaction checkpoint and in Save V23, where hydration validates it before any candidate state is committed (see SAVE_FORMAT.md). The live core registers `crash-responders-consistent` every 10 ticks; its pure check `validateCrashResponses` (in `ServiceDispatchSystem.ts`) throws when an active targeted job does not reference exactly one service incident with the identical target, when two active jobs claim one crash, when a terminal targeted job is still referenced by an outbound/servicing vehicle (only a returning or idle vehicle may hold a failed one, matching recall semantics; a completed job may be held by no vehicle), or when the referenced crash is missing (a returning pair no vehicle is actively serving, whose crash already ended and was pruned, excepted — a present crash record is always compared) or its segment, lanes or required response disagree with the target. `LegacySimulationCore` never creates crash incidents or roadway targets, so its jobs keep building dispatch.

The live core registers the `transportation-3r-consistent` kernel invariant in `SimulationCoreBase.ts` every 100 ticks. Its check is the pure snapshot validator `validateTransportation3R` in `TransportNetworkStore.ts`, assembled from the runtime's public network, intersection, dynamic-routing, parking and incident snapshots; it only reads them, so it cannot trigger rebuilds or perturb deterministic state. It throws on duplicate network ids, unresolved lane/carriageway/segment/junction/movement references (checked in both directions), non-safe-integer counts and ticks, signal-control/queue/credit references to unknown junctions or movements or a vehicle queued twice, corrupt signal-timing entries (unknown or duplicate junction, fractional fields, durations not summing to the cycle, or an offset outside the cycle), non-finite dynamic-routing costs and cost/blocked keys naming unknown carriageways or movements, last stepped ticks naming unknown junctions, parking occupancy outside capacity or reservations exceeding occupied spaces or naming unknown facilities, corrupt curb-regulation overrides (unknown or duplicate segment, unknown regulation, non-array field), incidents whose window or capacity multiplier is invalid, and active incidents referencing missing segments or lanes. A network rebuild ends active incidents on demolished segments or lanes (they stay in history until pruned), purges `lastSteppedTicks` for removed junctions and curb overrides for removed or arterialized segments, and `updateCosts` treats carriageway identity as part of its fingerprint so an equal-cost topology swap rebuilds routing keys. References the owning systems can legitimately hold stale at a tick boundary are deliberately not checked: ended incidents keep referencing segments removed after they ended as history (read only for persistence and statistics), and parking facilities for demolished buildings are retired (not deleted) while they hold vehicles. `LegacySimulationCore` does not register it.

## Save V9 (Urban Fabric layer)

Save V9 extends the complete V8 World Foundation envelope with:

- `urbanFabric: CadastralSnapshot`;
- `zoningV2.parcelAssignments`;
- `buildingsV2`;
- `propertyMarket`.

V9 hydration restores the V8 candidate first, replaces the canonical cadastre, rebuilds legacy lots from that cadastre, validates all live Urban Fabric parcel references, then restores parcel zoning, `BuildingV2`, and property-market state. Historical property transactions may reference retired parcel IDs only when those IDs are recognized by persisted cadastral lineage.

The Task 13 runtime-mutation work does **not** change the schema: Save V9 remains `0.9.0-urban-fabric`, and Save V8 remains an explicit historical compatibility format.

## Presentation boundary

`EconomyPanel.deriveEconomyAdvice` is a pure presentation read model over the existing `EconomyDomainSnapshot` and optional `SkilledLaborSnapshot`. It derives at most three stable priorities, preserving the distinction between observed conditions and suggested investigations. It owns no simulation state, command, cache, score or save fields. Detailed labor classifications are unavailable immediately after hydration until the labor owner next updates; the panel reports that gap instead of retaining stale diagnostics. See [UX-07 economy advisor](UX07_ECONOMY_ADVISOR.md).

Rendering and UI remain read-only consumers of simulation authority. The production world renderer is `engine/prism/web`, which draws with WebGL 2 what `game/src/scene` lays out, with the existing `IsometricCamera` projection/input contract.

The renderer owns presentation-only GPU scene state for terrain, zoning, roads, structures, moving vehicles, overlays, parcel selection, and tool previews. It may derive visual geometry from authoritative snapshots, including `CadastralGraph.parcelPolygon()`, but it does not call simulation mutation APIs or create persistent state.

GFX-03 retained road and object layers preserve deterministic painter order while using spatial buckets for broad-phase viewport rejection and individual anchor-relative sprite bounds for narrow-phase culling. A tall sprite remains visible when any part of its actual image crosses the viewport, even if its anchor is outside. Camera pan, zoom, viewport resize, and static-scene rebuilds invalidate visibility; decorative `tree:` drawables are omitted below camera zoom 0.65, while roads, buildings, civic assets, and selection/analytical overlays remain eligible for rendering. `debugSceneStats()` exposes visible and culled drawable counts for viewport checks. These are local Pixi presentation decisions, not new simulation authority or saved data.

Urban Fabric presentation includes:

- cadastral parcel/frontage overlay;
- selected parcel zoning-envelope overlay;
- parcel redevelopment diagnostics;
- canonical parcel inspector;
- parcel selection routed through the renderer/tool compatibility coordinate seam.

Analytical overlays are mutually exclusive so presentation state cannot ambiguously claim multiple active analytical modes. Selecting a parcel does not mutate cadastre, zoning, or property state.

Legacy Canvas2D renderer/pass files are transitional migration references and are not instantiated by the production `GameApp` path. Equivalent specialized GPU parity can replace and eventually remove them without changing simulation ownership.

## Desktop and module-loading boundary

The Windows desktop runtime uses Electron as a hardened local host around the same `dist/` application used by browser development. The desktop window loads local packaged content only, disables Node integration, enables context isolation and sandboxing, and denies unexpected navigation/window creation.

Electron owns application-window lifecycle only. No simulation state crosses into the Electron main process and no generic IPC surface exists in the current tranche.

The page is a WebAssembly program with one small loader, `engine/prism/web/start.js`. It loads nothing from other hosts.

Ticks run on a thread that shares memory with the page, where the browser allows that, and on the page otherwise. The page shows a city that the thread never changes: `engine/prism/web/src/ticks.rs` gives the thread a copy, and the page swaps in what comes back unless an edit came first. Edits always run on the page. `engine/prism/game/src/pace.rs` decides when ticks are due. See [ADR 0007](adr/0007-background-ticks.md).

## Determinism and validation invariants

Urban Fabric 2.0 locks these invariants:

- identical authoritative input and mutation order produce identical runtime mutation results and canonical snapshots;
- cadastral topology contains no duplicate IDs, orphan nodes, invalid shared boundaries, overlapping private parcels, invalid frontage/access references, or lineage cycles;
- split/assembly/right-of-way operations conserve controlled land area within tolerance;
- failed low-level and cross-domain runtime mutations are atomic;
- forced commit failure restores cadastre, zoning, canonical buildings, property state, and the derived lot facade byte-for-byte;
- canonical parcel IDs are distinct from legacy lot IDs;
- legacy lots are derived from cadastre rather than independently authoritative;
- canonical buildings reference existing parcels and preserve surviving identity through parcel rewrites and continued simulation;
- current parcel zoning/property references cannot dangle after mutation or hydration;
- historical property transactions preserve retired parcel identity through cadastral lineage;
- V8 migration to V9 is deterministic and does not fabricate legal history;
- Save V9 round-trip and continuation preserve canonical identity;
- `WorldFoundation` remains the only physical/geographic authority;
- presentation reads state but does not manufacture simulation outcomes.

## Verification boundary

Urban Fabric acceptance now includes:

- cadastral geometry/topology and mutation suites;
- dimensional zoning, buildable envelope, compliance, massing, mixed-use metrics, lifecycle, renovation, HBU, property, assembly, and redevelopment tests;
- runtime proof that developer awards and canonical buildings originate from cadastral parcel identity;
- runtime split/assembly/right-of-way/easement coordination across cadastre, zoning, buildings, property, and derived lots;
- twin-core deterministic mutation-sequence equivalence;
- injected live-commit failure with byte-for-byte cross-domain rollback;
- Save V9 round-trip/migration/reference validation, including historical transaction lineage;
- deterministic fixed-seed mutation fuzzing with per-step graph validation and controlled-area conservation;
- compiled browser coverage for Urban Fabric overlays, parcel inspection, `BuildingV2` materialization, Save V9, and post-load canonical ID preservation;
- production-path contract coverage proving `GameApp` uses the WebGL renderer and the Electron host is local/sandboxed;
- all inherited Phase 1R, Phase 6/7, Urban Fabric, and isometric functional/visual gates.

GitHub remains the durable canonical source of truth. The desktop GPU runtime was verified on PR #98 head `725c9cec`, merged into `main` as `c2e7befd`, and is now the production presentation path. Deferred Canvas2D parity work remains non-authoritative presentation migration work and does not alter simulation or persistence ownership.

### Pavement maintenance (TRN-01)

Transportation3R owns one sparse pavement wear row per worn physical road segment, keyed by the existing 3R ID. Its pre-routing pass uses the current edge load and existing wetness every 50 ticks, before crash generation reads the resulting pavement condition. No wear mutation replaces the legacy road projection or changes topology revisions. World/road topology rebuilds prune departed keys, while a player resurfacing command uses the typed core transaction to debit the treasury and restore the selected tile's adjoining segments. The per-cadence condition book joins the authoritative transaction checkpoint and Save V28. See [Road wear and maintenance](TRN01_PAVEMENT_MAINTENANCE.md).

Civic institutions own each facility's resident staff attribution; regional recruits are the remaining staff. The skilled labor market reserves resident civic employees before matching private jobs and includes them in citywide employment. A civic staffing change invalidates the labor allocation without running an extra production cycle. The `civic-employment-consistent` invariant checks that civic and private employment share one worker pool at each production clearing. On live-core building demolition the core reconciles dispatch, incident, vehicle and waste references immediately, keeping live state aligned with save sanitation; the frozen V7 oracle retains its prior lifecycle. Save V29 and the authoritative checkpoint preserve the attribution. See [Civic employment](CIV01_CIVIC_EMPLOYMENT.md).

Utility, service facility, dispatch job, incident, traffic, trip, transit, freight, shipment, firm and property transaction systems validate their own persisted ID counters and duplicate IDs before restore. See [Entity ID counter integrity](KRN01_ENTITY_COUNTERS.md).

At each household life-cycle month the live core passes the last education service ratio to the household registry's aggregate graduation calculation, using zero when there are no eligible pupils. Enrollment, access, funding and teaching quality therefore affect the recorded graduation flow. The existing life-cycle total remains owned, saved and checkpointed by the household registry; this does not create individual education or skills state.

The stop Inspector can request a one-off transit journey between two existing stops. `MobilityScheduler` reuses the ride-segment calculation, cost epoch, current road topology and transit revision from the existing mobility model, but uses a separate derived graph and temporary searches, so the request does not populate the simulation's route caches or create trips, charges or history. The estimate uses nominal headway and the existing weighted planner. Elapsed time sums the leg times, excluding the fare weight and synthetic transfer penalty used to rank routes. Walking-only connections are explicitly distinguished. Vehicle arrivals, available seats, accessible boarding and arbitrary parcel endpoints are outside this estimate. An opt-in low-gradient profile checks actual street-to-stop connections and reuses the live reduced-mobility route constraint; it does not determine interior or vehicle accessibility. WorldFoundation owns the elevations, MobilityScheduler routes each affected subset and the existing PassengerQueueSystem owns its weighted cohort. No save fields change. See [Low-gradient transit approaches](MOB05_ACCESSIBLE_APPROACHES.md).

The parcel Inspector offers a separate frontage-to-frontage preview. It resolves recorded cadastral road references, adds walking links to a dedicated derived graph and uses a multi-source search over all valid frontage nodes. It reports missing frontage and disconnected routes; it does not mutate the live routing graph, create travelers or persist preview state. Walking follows road links as a proxy and does not establish step-free access or door-to-door connectivity. See [Parcel journey estimates](TRN07_PARCEL_JOURNEYS.md).

### MOB-04 shared-street bicycle planning

A player can inspect a parcel and estimate a journey to another parcel. The
cycling result uses the same recorded frontages and the live movement-aware
road graph, not a second bicycle map. It runs on demand, uses bicycle
permissions, avoids arterial cells at origin, destination and along the route,
and honors the current blocked movements and carriageways. The model assumes
15 km/h on local streets and 12 km/h on collectors and adds the graph's
movement and incident penalties. Multiple frontages are considered in stable
order and equal-cost ties are deterministic. The response gives distance and
modeled ticks; it does not certify safety, establish protected bike lanes,
spawn riders, allocate demand, or add fields to the save.

## Route planning

`RoutePlanner` (`src/simulation/traffic/PathfindingSystem.ts`, `engine/prism/city/src/planner.rs`) finds ways with the time in mind. `Transportation3RRuntime.createRoutePlanner` makes one from the live network, signals and incidents, and the other systems tell it what is on the streets. It owns no state: plans follow from positions that are already saved, so there is no save field, and a loaded city comes to the same plans.

- **Cars** know where the cars that are on their way will be, in slots of ten ticks up to 400 ticks ahead, how long queues at stops and signals will be when they arrive, and when lights turn green. Trips that start in the same round take each other into account, so they spread over streets before these are full.
- **On the way**, some of those who drive look around every ten ticks, when a tenth of the homes send out new trips: a sixth of the cars, in turn, and every other time all trucks and service vehicles. They only leave their way if they are held up and another way saves at least a fifth of the time that is left, and more than ten ticks. Vehicles in a queue stay there.
- **After road changes**, a car whose way is gone looks for another one from where it is. It only fails if there is none.
- **Sirens** let emergency vehicles skip queues and most of the delay on full streets.
- **People on foot and bicycles** prefer calm, flat streets and crossings where they do not wait long.

Planned times decide where people go, not whether or how. The cost that mode choice and the access score use is still the time on the streets of the way, without queues, so growth does not depend on how routes are planned. Transit keeps its lines. Trucks still get their first way from `findLegacyRoute` at dispatch.

## Road tolls

`Tolls` (`engine/prism/city/src/tolls.rs`) owns the toll points, one rate for all of them, and the money that the treasury has not got yet. Players put points on road cells with the Toll point tool, for $1,500 each, and set the rate in the City panel.

- **Who pays:** every traveler in a private car, each time the car leaves a cell with a point, also in the middle of a trip. Trucks, transit and service vehicles pass free.
- **What it does:** a toll counts as money when people choose between driving and other ways, so those who earn less avoid it more. Cars look for the best way with the toll in mind, at the value of money of the middle band, when they set out and when they look around on the road.
- **Where the money goes:** it is kept until the next month, when `budget::settle` credits it as "Road toll revenue". It counts as recurring income for the operating credit.
- **Without tolls** a city goes on exactly as it did before there were any. A point goes with its road.

Tolls are saved as an optional field; see [the save format](SAVE_FORMAT.md#road-tolls).

## Emissions

`Carbon` (`engine/prism/city/src/carbon.rs`) owns the count of traffic since the last settlement, the footprint of the last month, the share of clean power and the climate agreement. It has no power or traffic of its own: `city/src/city/carbon.rs` reads how full `Traffic` says that streets are after each tick, and what `Supply` served when a month ends. `budget::settle` posts what the region pays as "Climate agreement"; clean power and what the city pays the region are operating costs. See [Carbon policies](ENV06_CARBON_POLICIES.md).

`Utilities` also owns what each power station runs on. `Skies` (`engine/prism/city/src/renewables.rs`) says what a station gives in the weather of a tick, and has no state. `power::rate` uses wind and sun before gas, and `City::own_clean_power` says how much of the supply they gave, so that `Carbon` does not count it. `Utilities` owns what the battery of a park has stored; `power::rate` plans what batteries give and take, and `City::use_batteries` changes them once in each round. See [Wind and solar parks](ENV06_WIND_SUN.md).

## Profits of firms

`Stocks` of a firm says what its goods cost, and `Ledger` in `engine/prism/city/src/economy/accounts.rs` compares that at each settlement with the settlement before, which `Account::stock` remembers. Only goods that are gone are a cost, for the profit and for the health of the firm. Money still moves when goods arrive. Shops sell at `shop_price`, which only `stocks.rs` knows. See [Profits of firms](SIMULATION.md#profits-of-firms).

## Flood insurance

`FloodInsurance` in `engine/prism/city/src/flood_insurance.rs` owns the cover of the city and what insurers still have to repair. `City::soak_buildings` tells it what buildings lost, and `City::repair_flood_damage` lets it give that back through `wear::restore`, once in each round without a flood. The premium is worked out from the buildings and the flood risks each month and is not kept. See [Flood insurance](RSK03_FLOOD_INSURANCE.md).

## Rebuilding after disasters (RSK-04)

`Reconstruction` in `engine/prism/city/src/reconstruction.rs` owns what floods and earthquakes took that no insurer covers, whether and in which order the city repairs it, which buildings are stronger, whether crews make others stronger before anything happens, and what the city owes the crews. `City::soak_buildings` tells it of the damage at the same time as the insurers, and `City::shake_buildings` of what earthquakes did, and `City::rebuild` lets crews give it back through `wear::restore`, once in each round after the insurers. Stronger buildings take half of the damage in `wear::soak`. What repairs would cost is worked out and not kept. See [Rebuilding after disasters](RSK04_RECONSTRUCTION.md).

## Profit tax

`ProfitTax` in `engine/prism/city/src/profit_tax.rs` owns the rate, whether new firms are spared, and the money that the treasury has not got yet. `Ledger` takes the tax when it settles the books of a firm, and returns the sum to the city, which hands it to the treasury at the end of the month. The panel reads `City::forecast_profit_tax` and changes nothing. See [Profit tax](ECO04_PROFIT_TAX.md).

## Cemeteries and high schools (CIV-06)

`Funerals` in `engine/prism/city/src/funerals.rs` is the only authority on cemeteries, crematoriums, their graves and who waits for a funeral. `Households` stays the authority on who died, and tells it once a month. High schools are ordinary facilities of `Services`; which children have a seat there is worked out by `City::high_schools` and never saved. See [Cemeteries and hearses](CIV06_FUNERALS.md) and [High schools](CIV06_HIGH_SCHOOLS.md).

## Prices, wages and household books (ECO-08)

`Markets` in `engine/prism/city/src/economy/markets.rs` is the only authority on what goods and work cost compared to usual. `Economy` moves it once a month, and `City::incomes` hands the wages to firms and households. `Books` in `engine/prism/city/src/household_books.rs` belongs to `Households`, and every change of what they have or owe is posted there with its other side. `property::Ledger` gets the rent that `Households::rents` says renters pay. See [Prices, wages and the money of households](ECO08_PRICES.md).

Offices are firms like others. How many jobs a city lacks is worked out from the firms by `Economy::job_gaps` and never saved. See [Offices, customers and jobs that are missing](ECO08_OFFICES.md).

A building can have homes and a firm. `Definition::has_homes` says whether people live there; the zone only says which zone it belongs to. See [Homes above shops](ECO08_MIXED_USE.md).

`Areas` in `engine/prism/city/src/areas.rs` owns the areas that players draw and their rules. `City::tax_factor`, `Areas::largest_at`, `City::car_deterrents` and `Services::funding_at` bring them to taxes, lots, streets and services. The districts of `field_services` only serve reports. `Goals` also owns which step of its tools a city has reached; only `tools::lock` in `game` asks for that. See [Policy areas](GAM02_POLICY_AREAS.md).

## What a city can have (MOD-07)

`Definitions` in `engine/prism/city/src/definitions.rs` is the only authority on which buildings, goods, trades, sectors and sets of rules there are. It reads those of the game from `city/content/stock.json` and adds the mods of the city, which it checks first. `Economy` has a reference to the same one. `Numbers` in `city/src/numbers.rs` has what services, utilities, streets and transit cost and can do, from `city/content/numbers.json`; mods cannot change it. See [Mods](MOD07_MODS.md).

## Shelters (SOC-02)

`Shelters` in `engine/prism/city/src/shelters.rs` is the only authority on where shelters are and how many beds each has. `Residents` stays the authority on who has no home. How many of them have a bed is worked out from both and from the share of its bills that the city pays, and never saved. When a month ends, a city can keep as many people as its homes have room for, and those without a home for whom there is a bed. Newcomers still come for homes only. See [Shelters](SOC02_SHELTERS.md).

## City homes (SOC-05)

`PublicHomes` in `engine/prism/city/src/public_homes.rs` is the only authority on which buildings the city owns, and on the rents that the treasury has not got yet. The buildings are in `Buildings` and age as all others, and `Residents` stays the authority on who lives where. The market offers these homes for rent only, for $500 at most, and only to people with low incomes. The land market gives their ground no private owner, and developers cannot replace them. Tenants, rents and upkeep are worked out and never saved. See [City homes](SOC05_PUBLIC_HOMES.md).

## Rent assistance

`RentAssistance` in `engine/prism/city/src/rent_assistance.rs` owns the help that players chose and what the treasury still owes for it. `Market` works out what people of each income pay for each home, and everything that asks what a home costs someone goes through `Offer::cost_for`. Rents themselves stay the same. `Households` pay what is left, and the treasury pays its share with the bills of the next month. See [Rent assistance](SOC05_RENT_ASSISTANCE.md).

## Rent limit (SOC-05)

`RentLimit` in `engine/prism/city/src/rent_limit.rs` owns how much rents may rise, and what each home of a private owner cost when the limit began for it. `City::appraise_homes` gives the most that a home may cost to `Market`, which lets renters pay that or what the market asks for, and `City::follow_rents` lets the limit know of new buildings. `Offer::held_back` is what the limit takes off. `City::age_buildings` and `Plot` read it for repairs and new projects. See [Limits on rents](SOC05_RENT_LIMIT.md).

## Minimum wage (SOC-01)

`City` in `engine/prism/city/src/city/minimum_wage.rs` keeps what firms have to pay at least. `Incomes` in `city/src/homes.rs` is the only place that turns it into what people of a band earn, and into what a job costs a firm. `Market`, `Households`, `City::wealth` and rent assistance ask it instead of `BandProfile`, and `EconomyInput` brings it to the firms. See [Minimum wages](SOC01_MINIMUM_WAGE.md).

## Long-term illness (HLT-02)

`LongIllness` in `engine/prism/city/src/long_illness.rs` owns the share of residents in each building who are ill for long, whether the city pays for check-ups, and what it owes for them. `City::follow_illness` brings it the air, stress, parks and doctors of each home at the end of a month; those stay with their own systems. `City::attendance` and `City::future_patients` read it. See [Long-term illness](HLT02_LONG_ILLNESS.md).

## Lights in parks (PUB-01)

`City` owns whether parks have light. The needs of homes for the police get smaller by what parks nearby are worth. See [Lights in parks](PUB01_PARK_LIGHTS.md).

## Family allowance (SOC-01)

`FamilyAllowance` in `engine/prism/city/src/family_allowance.rs` owns what families get for a child and what the treasury owes for it. `Incomes` carries the amount to `Households`, which adds it to the income of a month. See [Family allowance](SOC01_FAMILY_ALLOWANCE.md).

## Tuition fees (EDU-02)

The college in `Training` has a fee. `City` works out who still wants to come, and the settlement gets the upkeep less the fees. See [Tuition fees](EDU02_TUITION.md).

## A board for water prices (INS-01)

`UtilityBoard` in `engine/prism/city/src/utility_board.rs` owns whether a board sets the prices of water and sewage, and works them out after each settlement. `WaterCharges` and `SewageCharges` still own the prices, and the mayor cannot change them meanwhile. See [A board for water prices](INS01_UTILITY_BOARD.md).

## Taxes of other towns (REG-04)

`Neighbors` in `engine/prism/city/src/neighbors.rs` follows from the seed of the map and the year, and nothing about it is saved. Demand and founders of firms ask it how high a tax rate seems; what the city collects does not change. See [Taxes of other towns](REG04_NEIGHBORS.md).

## A warmer climate (ENV-07)

`Fate` in `engine/prism/city/src/weather.rs` decides what comes in which year. It also has how much warmer each year is, which brings more heat waves, droughts, storms and floods. Nothing is saved. See [A warmer climate](ENV07_WARMING.md).

## Scarce goods in the region (ECO-07)

`Shortage` in `engine/prism/city/src/shortages.rs` follows from the fate of the city and the year, and nothing about it is saved. The economy adds its surcharge to what gateways ask for and to the loads that arrive from there. See [Scarce goods](ECO07_SHORTAGES.md).

## Opening hours (LIF-01)

`City` holds until when shops may be open, and `engine/prism/city/src/nightlife.rs` has what that changes. Sales, visitors, crime and stress read it and stay with their owners. See [Opening hours](LIF01_OPENING_HOURS.md).

## Medicines (HLT-04)

`LongIllness` in `engine/prism/city/src/long_illness.rs` owns whether the city pays for medicines, together with check-ups and the bill for both. See [Medicines](HLT04_MEDICINES.md).

## Reserve fund (FIN-02)

`ReserveFund` in `engine/prism/city/src/reserve_fund.rs` owns its size and balance. The city round takes from it before `settle` and pays into it afterwards, always with a posting of the treasury. See [Reserve fund](FIN02_RESERVE_FUND.md).

## Bad times in the region (REG-05)

`Slump` in `engine/prism/city/src/slumps.rs` follows from the fate of the city and the year, and nothing about it is saved. `City::sales` gives firms, exports and visitors how much people buy of the usual. See [Bad times in the region](REG05_SLUMPS.md).

## Trees along streets (PUB-01)

`StreetTrees` in `engine/prism/city/src/street_trees.rs` owns whether the city cares for them and how far they are. `City::air` and `City::local_heat` read it; streets stay with `Roads`. See [Trees along streets](PUB01_STREET_TREES.md).

## Promises before elections (POL-08)

`City::promise` is the one promise of the mayor; its rules are in `engine/prism/city/src/promises.rs`. It is reviewed at the end of each month, before elections, and `opinion_among` adds what it wins or loses to the votes. How satisfied residents are never depends on it. See [Promises before elections](POL08_PROMISES.md).

## Family doctors (HLT-01)

`FamilyDoctors` in `engine/prism/city/src/family_doctors.rs` owns whether the city pays them and the share of residents who have one. `City::future_patients` sends fewer patients to clinics by it; beds and waiting stay with `Patients`. See [Family doctors](HLT01_FAMILY_DOCTORS.md).

## School buses (EDU-06)

`Attendance` in `engine/prism/city/src/attendance.rs` owns whether there are school buses, and the bill for them. `coverage::access` and `coverage::schooling` get from it how long the way to school takes. See [School buses](EDU06_SCHOOL_BUSES.md).

## Groups of neighbors (SOC-06)

`Community` in `engine/prism/city/src/community.rs` owns how the city helps groups and the share of residents in one. `City::stress_with` lowers what money and debts weigh by it, and members join more slowly the more households are under stress. See [Groups of neighbors](SOC06_COMMUNITY.md).

## Building code (RSK-03)

`Reconstruction` in `engine/prism/city/src/reconstruction.rs` owns since when new buildings have to be stronger. `City::check_new_buildings` notes those that were planned since then once they open, and `LotConditions::with_code` makes building dearer. See [Building code](RSK03_BUILDING_CODE.md).

## Ramps and lifts (SOC-03)

`StepFree` in `engine/prism/city/src/step_free.rs` owns whether the city builds them and how much is done. It raises the share of workers who get to work in the input of the economy; the network and trips stay as they are. See [Ramps and lifts](SOC03_STEP_FREE.md).

## Ground water (ENV-03)

`Groundwater` in `engine/prism/city/src/groundwater.rs` owns how much there is and whether water plants pump it. `Sources` hands what wells bring to the plan of the water supply. The depth of ground water in the terrain is something else: it says how deep one can dig. See [Ground water](ENV03_GROUNDWATER.md).

## Apprentices (ECO-05)

`Training` in `engine/prism/city/src/college.rs` also owns whether the city pays for apprentices, and counts those who are done with the graduates. The last report of the labor market says how many can learn. See [Apprentices](ECO05_APPRENTICES.md).

## Skilled newcomers (EDU-04)

`Training` in `engine/prism/city/src/college.rs` also owns whether the city helps skilled people to move there, and counts them with the graduates. See [Skilled newcomers](EDU04_RECRUITING.md).

## Deadlines for permits (LAW-06)

`Deadlines` in `engine/prism/city/src/deadlines.rs` owns whether the city has them and what they cost. `Permits` gets a `Procedure` that says whether there is a hearing and a deadline. See [Deadlines](LAW06_DEADLINES.md).

## Crowds of visitors (TOU-05)

`Hotels` owns how many of their rooms hotels rent out. `engine/prism/city/src/crowds.rs` has how many residents mind the guests, which public opinion reads. See [Crowds](TOU05_CROWDS.md).

## Bargaining with the region (POL-07)

`Grants` in `engine/prism/city/src/grants.rs` also owns whether the region changed its offer, and by which rules it does. See [Bargaining](POL07_BARGAINING.md).

## Advertising for the city (IDN-03)

`Advertising` in `engine/prism/city/src/advertising.rs` owns where the city advertises and how many have heard of it. `City::interest` reads it together with what `Specialties` knows. See [Advertising](IDN03_ADVERTISING.md).

## Nearness of jobs and people (URB-06)

`Nearness` in `engine/prism/city/src/nearness.rs` owns what share of all jobs and residents is near each block of the map. `City::lot_conditions` is the only one that turns it into prices, through `City::way_there`. See [Nearness](URB06_NEARNESS.md).

## Services and supplies by place (URB-06)

`City::services_at` and `City::supplies_at` in `engine/prism/city/src/city/local.rs` are how prices, projects and firms ask what a place gets. They own nothing: they read what services and utilities measured. See [Services and supplies by place](URB06_LOCAL_CONDITIONS.md).

## Abandoned buildings (URB-06)

`City::run_land_market` sets and clears the status `Abandoned` of a building, and `City::abandoned` lists those buildings. Homes and firms only read it. See [Abandoned buildings](URB06_ABANDONED.md).

## Noise, neighbors and sales nearby (URB-06)

`City::surroundings` reads street noise, abandoned buildings and the sales of `HomeMarket`, and says what they do to a place. It owns nothing. See [Noise, neighbors and sales nearby](URB06_SURROUNDINGS.md).

## Power lines

`lines::carry` works out what the lines along streets carry, from the roads, the stations and what buildings need. It has no state. `power::rate` calls it in each power pass and turns the result into what each building gets, which `City::supply` owns. `City::power_lines` keeps what lines carried in the last pass for the map and the inspectors; nothing that happens in the city depends on it, and saves leave it out. See [Power lines](UTL11_POWER_LINES.md).

## Pipes, sewers and dirty ground

`Soil` in `engine/prism/city/src/soil.rs` owns how dirty the ground is. `City::pump` adds what `sewage::plan` could not collect, and a monthly system lets it fade and run downhill. Water plants, health, stress and land prices read it, through `Sources::with_soil` and `City::harm_at`. Pipes and sewers have no state: `water::plan` and `sewage::plan` ask `lines::carry` what gets through. See [Pipes, sewers and dirty ground](UTL11_PIPES.md).

## Heating

`Heating` in `engine/prism/city/src/heating.rs` owns the heating plants and how cold buildings are. `City::rate_utilities` has plants send heat, adds what is missing to the demand for power, and keeps who is cold once power is shared out. Health, stress and land prices read the cold through `City::harm_at`. See [Heating](UTL11_HEATING.md).

## Journeys to real places

`Households` own who works where, and `coverage::schooling` which school has a seat for whom. `City::leaving_homes` in `engine/prism/city/src/city/travel.rs` only reads them, and leaves out those whom `Traffic` still has on the road. `Travel` puts people into trips and splits them between ways, and `Parking` owns the places that their cars take. See [Journeys to real places](TRN08_JOURNEYS.md).

`Junctions` own who may enter a street and who waits for it, also trucks, whose way `Trucks` own. `Transit` owns lines, stops and the tunnels between metro stations, and gives passengers of a deleted line their money back; `City` pays for tunnels and settles what the line cost. See [Full streets, tunnels and lines that end](TRN08_STREETS.md).

`Travel` owns how well journeys from and to each block went (`Reached`), and `Nearness` how far the ways out of the city are. `City::way_there` puts them together for a lot, and prices, developers, firms and stress ask only that. See [How good journeys are, place by place](TRN08_ACCESS.md).

`Services` own how many vehicles each facility has. `coverage::schooling` and `coverage::access` share out what facilities can do among buildings, once for each department, and nothing else works out how well a service reaches a place. See [Services that run out](CIV06_SHARED_CAPACITY.md).

## Early warning of the flu (HLT-06)

`Flu` in `engine/prism/city/src/flu.rs` also owns whether a laboratory looks for the flu. See [Early warning](HLT06_EARLY_WARNING.md).

## Credit history (GOV-05)

`CreditHistory` in `engine/prism/city/src/credit_history.rs` owns how far lenders trust the city. It notes each settlement, and `Bonds::offer` reads it. See [Credit history](GOV05_CREDIT_HISTORY.md).

## Culture and traditions (LIF-02)

`Culture` in `engine/prism/city/src/culture.rs` owns how much the city pays for culture and how strong the traditions of each district are. `City::stress_with` and `City::interest` read them. See [Culture](LIF02_CULTURE.md).

## Seasons for visitors (TOU-04)

`engine/prism/city/src/seasons.rs` has how many visitors want to come in each season. `City` keeps whether it holds a winter market. See [Seasons](TOU04_SEASONS.md).

## Research at the college (EDU-03)

`Research` in `engine/prism/city/src/research.rs` owns how much research the city pays for and how much is known. `Economy` gets the gain of factories from it with each run, and closing the college ends the effort. See [Research](EDU03_RESEARCH.md).

## Public hearings (LAW-01)

`Hearings` in `engine/prism/city/src/hearings.rs` owns since when the city asks neighbors and what it still owes for hearings. `Permits` makes new projects wait for them, and `City::temper` tells `Protests` when people march. See [Public hearings](LAW01_HEARINGS.md).

## Chronicle (HIS-04)

`Chronicle` in `engine/prism/city/src/chronicle.rs` owns the record of what happened. `City::write_chronicle` runs last in a round and reads the other systems; no rule reads the chronicle. See [Chronicle](HIS04_CHRONICLE.md).

## Counselors (HLT-05)

`Counselors` in `engine/prism/city/src/counselors.rs` owns whether the city pays counselors and what it still owes for them. `City::stress_with` reads the choice and how well healthcare reaches a building. The treasury pays the bill with the other services. See [Counselors](HLT05_COUNSELORS.md).

## People who leave because of stress (SOC-04)

`Leaving` in `engine/prism/city/src/leaving.rs` owns for how many months most households in a building are under stress, and who left in the last year. Each month, `leave_because_of_stress` reads the stress, which nobody owns, and `Households::send_away` lets whole households leave. See [Household stress](SOC04_STRESS.md).

## Petitions of firms (POL-04)

`Appeals` in `engine/prism/city/src/appeals.rs` owns what firms ask for, what the mayor promised them and which answers they remember. `review_appeals` tells it each month how high taxes are and how much power and water are missing. The economy reads the trust of firms, and public opinion the votes that it costs. See [Petitions of firms](POL04_FIRMS.md).

## What a city is known for (IDN-04)

`Specialties` in `engine/prism/city/src/specialties.rs` owns how well the city knows each trade, and which one it promotes. `run_city_round` tells it each month how many people work in each trade. The economy asks it when firms work and founders choose. See [What a city is known for](IDN04_SPECIALTIES.md).

## Clusters of firms (IDN-01)

Nobody owns clusters, as nothing is kept: `engine/prism/city/src/economy/clusters.rs` finds them from the firms that are open. `Economy` asks it how much more a firm makes, and how much a founder is drawn to a trade. Panels and the map ask the same functions. See [Clusters of firms](IDN01_CLUSTERS.md).

## Names of districts (IDN-02)

`Reputations` in `engine/prism/city/src/reputation.rs` owns what people say about each district. `run_city_round` updates it from public opinion before it prices homes, and `City::lot_conditions` gives it to the prices of land and homes. See [The name of a district](IDN02_REPUTATION.md).

## Pensions of city staff (GOV-04)

`Pensions` in `engine/prism/city/src/pensions.rs` owns whether staff earn pensions, what the city owes them and the fund. `run_city_round` asks it for the next month, puts that into the bill, and tells it afterwards which share the city could pay. The fund is not a part of the treasury. See [Pensions of city staff](GOV04_PENSIONS.md).

## Mayors who change their mind (POL-08)

`Reversals` in `engine/prism/city/src/reversals.rs` owns what the main rules were at the end of the last month, as numbers, and which of them changed in the last year. Each rule stays with its own system; `City::rules_of_now` reads them all. `City::opinion_among` takes the doubt of voters from their trust, and newspapers write about it. See [Mayors who change their mind](POL08_REVERSALS.md).

## Tax on emissions (ENV-02)

`EmissionTax` in `engine/prism/city/src/emission_tax.rs` owns the rate that factories pay for dirty air and what the treasury has not got yet. `EmissionRules` has that rate and the rule for filters, and decides which factories use filters; both `City::air` and the work of firms ask it, and nothing stores the answer. `Ledger` takes the tax when it settles a firm. See [A tax on emissions](ENV02_EMISSION_TAX.md).

## Subsidies for firms (ECO-04)

`Subsidies` in `engine/prism/city/src/subsidies.rs` owns which firms get a part of their wages from the city, how large it is, and what the treasury has not paid yet. `Ledger` books the money when it settles a firm, from the account of the city to that of the firm, and `City::run_economy` hands the sum to `Subsidies`. See [Subsidies for firms](ECO04_SUBSIDIES.md).

## Going to school (EDU-01)

`Attendance` in `engine/prism/city/src/attendance.rs` owns the share of pupils who are at school, whether the city pays for meals there, and what it owes for them. `City::follow_attendance` brings it the pupils, poverty, stress and flu of each home at the end of a month; those stay with their own systems. `City::graduates` reads it. See [Going to school](EDU01_ATTENDANCE.md).

## Justice (LAW-05)

`Justice` in `engine/prism/city/src/justice.rs` owns what follows for people whom the police caught, how many are in prison, in training or out again, and what the city owes for them. `Emergencies` counts the crimes to which the police came in time, and hands that over in the same tick. `City::find_needs` multiplies the need for police of each building with `Justice::crime`, and nothing else reads it. See [Justice](LAW05_JUSTICE.md).

## Heritage (LAW-04)

`Heritage` in `engine/prism/city/src/heritage.rs` owns which buildings are protected, since when and until when, and what the city owes for their repairs. `City::clear` and the plan for redevelopment ask it before anyone replaces a building. `City::age_buildings` adds the part of the city to the care of a building, and the settlement pays for it. `HeritageAccess` is worked out for homes nearby and is not saved. See [Heritage](LAW04_HERITAGE.md).

## Cities without money (GOV-06)

`Rescue` in `engine/prism/city/src/rescue.rs` owns for how many months in a row the city could not pay its bills, what it owes the region, and when it last refused to pay its bonds. `City::run_city_round` pays the region before the bills and notes each settlement. `City::set_taxes` and `City::bond_offer` ask it for the conditions, and `City::opinion_before` for the voters that a default lost. The bonds stay with `Bonds`, the cash with `Treasury`. See [Cities without money](GOV06_RESCUE.md).

## Compensation for private buildings (LAW-03)

`City::compensation` in `engine/prism/city/src/city/compensation.rs` says what the city pays to tear down a private building. It takes the worth from the same rule as the land market in `city/src/city/renewal.rs`. `City::clear` is the only place that charges it, after everything that can refuse the edit and before anything changes. The money leaves `Treasury`, and goes to the owner in the property `Ledger` if they have an account. The preview in `game/src/preview.rs` tries the edit on a copy and writes no rule of its own. See [Compensation for private buildings](LAW03_COMPENSATION.md).

## Household stress (SOC-04)

Nobody owns stress, and nothing of it is saved. `City::stress` in `engine/prism/city/src/city/stress.rs` works it out from the incomes, savings and debts in `Households`, the costs of homes, the quality of services, the supply, travel, noise, parks and libraries. `City::run_services` reads it to say how many patients come, and `City::run_life_cycle` to say how many children are born. See [Household stress](SOC04_STRESS.md).

## Newspapers (MED-01)

`Press` in `engine/prism/city/src/press.rs` owns the issues of the last two years and since when the city publishes its books. `City::print_newspapers` runs once a month before anyone votes. It gives the papers what `City::public_opinion` measures, what happened in the month and what trouble there is, and changes none of that. `City::public_opinion` reads how much more voters care about a concern and how many a report lost. Alerts in `game/src/news.rs` are something else: they are for the player, and no resident reads them. See [Newspapers](MED01_NEWSPAPERS.md).

## Evictions (REA-02)

`Evictions` in `engine/prism/city/src/evictions.rs` owns the rule that players chose, when it begins, and how many people lost their home in the last month. What renters owe is the debt of `Households`. `City::hold_court` runs once a month after households settled: `Households::evict` takes a tenth of the cases out of their homes by chance, and `Residents` lets them look for another. They keep their savings and debts. `City::age_buildings` counts who does not pay when it works out the upkeep. See [Rent arrears and evictions](REA02_EVICTIONS.md).

## Incomes, savings and poverty (SOC-01)

`City::wealth` in `engine/prism/city/src/city/wealth.rs` works out who is poor and how incomes and savings are spread, from `Households`, `Market` and who in each household has work. It changes nothing. `WealthYears` in `engine/prism/city/src/wealth.rs` owns the numbers of the last ten years, which `City::settle_households` adds at the end of each year. See [Incomes, savings and poverty](SOC01_POVERTY.md).

## Social mobility (SOC-04)

`Mobility` in `engine/prism/city/src/mobility.rs` owns how many households rose and fell this year and last year. Once a month after births and deaths, `City::change_incomes` asks `Households::change_incomes` to let some households rise or fall by chance, with their savings and debts. Homes and the population stay as they are. `City::chances` only reads work, schools, the college and travel. See [Social mobility](SOC04_MOBILITY.md).

## Water charges

`WaterCharges` (`engine/prism/city/src/water_charges.rs`) owns the price of water, how much more or less firms pay (`city/src/tariffs.rs`) and the money that the treasury has not got yet. The water pass owns what each building gets, and stays the only record of it. After each pass, `city/src/city/water_charges.rs` multiplies readings by the price. `Households` takes the money from savings, and `Ledger` from the cash of firms; both lend what lacks. `budget::settle` credits the sum as "Water charges" once a month. See [Water charges](UTL09_WATER_CHARGES.md).

## Sewage charges

`SewageCharges` (`engine/prism/city/src/sewage_charges.rs`) owns the price of sewage, how much more or less firms pay (`city/src/tariffs.rs`) and the money that the treasury has not got yet. The sewage pass owns what each building sent and what plants collected, and stays the only record of it. After each pass, `city/src/city/sewage_charges.rs` multiplies collected readings by the price. `Households` takes the money from savings, and `Ledger` from the cash of firms; both lend what lacks. `budget::settle` credits the sum as "Sewage charges" once a month. See [Sewage charges](UTL09_SEWAGE_CHARGES.md).

## Public opinion

Nothing owns public opinion, because nothing stores it. `City::public_opinion` in `engine/prism/city/src/city/opinion.rs` works it out from the owners of what people judge: households, the housing market, services, utilities, travel, parks, taxes and water charges. The rules are in `city/src/opinion.rs`. It only reads. Of the simulation, only elections ask for it. The panel, the layer and the Inspector show the same answer.

## Elections

`Elections` in `engine/prism/city/src/elections.rs` owns the results of past elections, and with the last one whether the council watches the money. `City::hold_election` runs at the end of every 24th month, after households settled, and counts the votes that public opinion works out. After a defeat, `City::set_taxes` and `City::bond_offer` ask `Elections::tax_limit` and refuse what the council does not allow. `Taxes` still owns the rates, and `Bonds` the debt. The limit ends by itself on the next election day.

`Elections` also owns the campaign for the next election, if there is one. `City::start_campaign` checks everything before `Treasury` pays, and `City::hold_election` ends the campaign after the votes are counted. `City::public_opinion` gives its topic more weight in the votes and nowhere else, and `City::opinion_during` answers the same for a campaign that does not exist, for the panel.

`Elections` also owns who stands against the mayor in the next election, and who leads the council after a defeat. `City::review_opponents` runs at the end of each month, after protests, and asks `opponents.rs` who stands for what and whether the city got better at it. `Elections::is_defeated` is false once the council is content, so `Taxes`, `Bonds` and referendums ask the same authority as before. `City::opinion_without_opponent` answers only for the panel. See [Opponents](POL02_OPPONENTS.md).

`Elections` also owns the `Referendums` since the last election, in `engine/prism/city/src/referendums.rs`. `City::call_referendum` checks everything before `Treasury` pays. `City::hold_referendum` runs at the end of each month, after elections, and counts the votes that `City::opinion_on` works out. `Elections::tax_limit` and `Elections::allow_bonds` then take the answers into account, so `Taxes` and `Bonds` ask the same authority as before. `City::hold_election` forgets all referendums.

## Heat waves

Nothing stores heat waves. `HeatWave` in `engine/prism/city/src/heat_waves.rs` works out from the seed of the map and the year whether and when one comes. `City::weather_at` adds its degrees to the regional air, so that cooling, the Inspector and the outlook all see the same temperature. While one lasts, `run_service_round` gives the risk of each home to the need for healthcare. `City::heat_risks` works that risk out from the local air, the ages of the households and the power that arrives.

## Cooling centers

`CoolingCenters` in `engine/prism/city/src/cooling_centers.rs` owns whether public buildings open in heat waves, and what they cost since the last settlement. `Refuge` works out who goes where, from the services, the streets, the risks at home and the power that arrives; nothing stores that. `City::heat_risks` lowers the risk of those who find a place, so that the need for healthcare falls. `Treasury` pays the bill with the services.

## Droughts

Nothing stores droughts. `Drought` in `engine/prism/city/src/droughts.rs` works out from the seed of the map and the year whether and when one comes, and how dry it is. `Sources` in `engine/prism/city/src/water.rs` lowers what sources yield by that, so that the water pass stays the only one that says who gets water. `City` owns whether everyone has to save water, and `Consumer` has what a building needs with that rule. See [Droughts](RSK01_DROUGHTS.md).

## Storms

Nothing stores storms. `Storm` in `engine/prism/city/src/storms.rs` works out from the seed of the map and the year whether and when one comes, and how strong it is. `Obstructions` stays the only owner of what is in the way on streets and adds fallen trees, and `Health` of the state of stations and plants, which a storm only makes more likely to break. `StormCrews` owns whether crews stand by and what they cost since the last settlement. `Treasury` pays that with the services. See [Storms](RSK01_STORMS.md).

## Floods

Nothing stores floods. `Flood` in `engine/prism/city/src/floods.rs` works out from the seed of the map and the year whether and when one comes, and how high the water gets. `depths` in the same file works out from the `Terrain` of `World` which land is under water, each time that anyone asks, so earthworks count at once. `Obstructions` stays the only owner of what is in the way on streets and closes those in deep water for a round at a time, `Health` of the state of stations and plants, and `Lifecycle` of the condition of buildings. `FloodBarriers` owns whether barriers are put up and what they cost since the last settlement. `Treasury` pays that with the services. Both maps draw the water from `City::flooded` and change nothing. See [Floods](RSK01_FLOODS.md).

## Air pollution

Nothing stores the air. `City::air` in `engine/prism/city/src/city/air.rs` adds up what firms, power stations, vehicles, waste depots, trees and parks do now, each read from its owner, and `Air` in `air.rs` spreads it with the wind of the season. Amounts are whole numbers, so the order of the sources does not matter. The needs for doctors, the opinion of residents, stress and the prices of lots read it. `City` owns whether factories need filters, and firms pay for those with their other utilities. See [Air pollution](ENV02_AIR.md).

## Earthquakes

Nothing stores earthquakes. `Earthquake` in `engine/prism/city/src/earthquakes.rs` works out from the seed of the map and the year whether, when and where one comes, and how much the ground shakes at a distance. How soft the ground is comes from the `Terrain` of `World`. `Obstructions` stays the only owner of what is in the way on streets and adds rubble, `Health` of the state of stations and plants, and `Lifecycle` of the condition of buildings. `Reconstruction` owns which buildings are safer and what the crews are owed. See [Earthquakes](RSK01_EARTHQUAKES.md).

## People hurt by disasters

`Emergencies` stays the only owner of who needs help and of fires, `Calls` of whom that help is for, and `Responders` of the vehicles. `Casualties` in `engine/prism/city/src/casualties.rs` owns only which emergencies belong to the last disaster. `City::hurt_people` runs in each round before `soak_buildings` and `shake_buildings`, and works out by chance from the seed of the map who is hurt, so nothing takes numbers from the streams of other systems. Panels ask `City::help_for` what became of them. See [People hurt by disasters](RSK01_PEOPLE_HURT.md) and [the save format](SAVE_FORMAT.md#casualties).

## Inspections of buildings

`Inspections` in `engine/prism/city/src/inspections.rs` owns how many inspectors there are, how strict they are, which owners have to repair something, and fines that are not handed over yet. `City::inspect_buildings` runs each month after `age_buildings`. It repairs through `wear::restore`, as crews of the city do, and `Treasury` gets the fines with all other income. See [Inspections of buildings](LAW04_INSPECTIONS.md) and [the save format](SAVE_FORMAT.md#inspections).

## Fraud and oversight

`Oversight` in `engine/prism/city/src/oversight.rs` owns whether an official takes money, a scandal, and how many voters distrust the mayor for it. `City::review_city_hall` runs each month after the newspapers. `budget::settle` charges what is taken as a part of the operating costs, `Press` only reports, and `opinion_among` subtracts the distrust from the votes. See [Fraud, scandals and oversight](POL06_OVERSIGHT.md) and [the save format](SAVE_FORMAT.md#oversight).

## Flu

`Flu` in `engine/prism/city/src/flu.rs` owns the shares of the residents of each building who are ill or immune, whether the city offers vaccinations, what closes while many are ill, and what those cost since the last settlement. When flu comes follows from the seed of the map and the year. `run_service_round` lets it spread, before the needs of buildings are measured; the sick add to the need for healthcare. `City::attendance` tells the economy how many workers are there. Who lives where still belongs to `Households`, and jobs to the firms.

## City news

`News` in `engine/prism/game/src/news.rs` lists what `alerts` and the crash markers tell of a city, and remembers what they told before in this session. It also keeps the last messages shown after an edit or a save. It is presentation: it only reads the city, is not saved, and starts anew when another city is opened. Which kinds are muted is a choice of the player: `Muted` in the same file has it, and the page keeps it in the storage of the browser, not in saves.

## Search

`engine/prism/game/src/search.rs` finds tools, parts of panels, layers, news, what is on the map, occupied homes, streets, service districts, transit lines and residents. It is presentation: it only reads the city, and what it finds leads to the same actions as the buttons of the page. See [Search](UX04_SEARCH.md).

## Goals

`Goals` in `engine/prism/city/src/goals.rs` owns which goals the city has reached, and for how many months in a row it was good enough for the others. `City::goal_measures` reads how the city does from the systems that own that. The review at the end of each month is the only thing that reaches goals, and nothing in the simulation reads them. Players take rewards with `City::choose_reward`.

## Undo and redo

`Undo` in `engine/prism/game/src/undo.rs` keeps the save of the city from before each edit with a tool and each choice in the panels or in the Inspector, for a year of the game. Taking an edit back loads that save, and the page replaces its city with the result, as it does for a save that a player opens. It never changes part of a city, so no system has to know how to reverse an edit. Before that it keeps the city of now in the same way, which redo loads. The steps are not saved. Each step also has the [journal](#journal-of-edits) from then. See [Undo](UX02_UNDO.md).

## Journal of edits

`City` owns the `Journal` of what players did. All that they can change is in the list `edits!` in `engine/prism/city/src/city/edits.rs`, which makes the public methods, notes each edit that was not refused, and can make it again. The systems of a tick never note anything. The journal is not a part of saves, and nothing in the simulation reads it. `Recording` turns it into a file that plays the same session again. See [Recordings](KRN06_RECORDINGS.md) and [ADR 0009](adr/0009-journal-and-systems.md).

## City sounds

`engine/prism/game/src/sound/` decides what the city sounds like: `sources` reads vehicles, building sites and people, and `mix` turns them and the weather into six voices, each with a volume and a side. The page says where places are on the screen, so that the flat map and 3D share the rules, and plays the voices. Sounds own no state of the city and change nothing in it. The browser keeps the volume. See [City sounds](AUD01_CITY_SOUNDS.md).

## Clear map colors

`Colors` in `engine/prism/game/src/scene/palette.rs` decides which colors map layers have and which values get stripes. `Overlay` still has only values and labels, so that both ways to draw show the same. The page passes the choice to the flat map and to 3D, and the browser keeps it. See [Clear map colors](UX05_CLEAR_COLORS.md).

## Difficulty

`City` owns how hard it is, as a `Difficulty`, which only `City::begin` sets. `engine/prism/city/src/difficulty.rs` has what each level means. `City::fate` joins the level with the seed of the map to a `Fate`, and heat waves, droughts, storms, floods and the flu ask that whether they come, so none of them knows of levels. The treasury only changes with postings, also in the sandbox. See [Difficulty and sandbox](GAM01_DIFFICULTY.md).

## Save slots

`engine/prism/web/src/slots.rs` is the only code that touches the database `civic-foundry` of the browser. It keeps saves as `City::save_file` writes them and opens them with `City::load`. `engine/prism/game/src/slots.rs` decides what a click does and has no access to the city other than to read its numbers for the list. The regular save stays with `web/src/storage.rs`. See [Save slots](GAM01_SAVE_SLOTS.md).

`engine/prism/web/src/save_files.rs` turns cities into files and back, with the same `City::save_file` and `City::load`. It opens a file completely before it replaces the city on the map, and never writes to a slot. A file is no second authority: it is a copy, like a slot.

## Previews of edits

`preview::of` in `engine/prism/game/src/preview.rs` uses a tool on a clone of the city and reads the outcome and the cost from that. It gets the city read-only, has no rules or prices of its own, and drops the clone. The page decides when to ask and shows the text. See [Previews of edits](UX02_PREVIEWS.md).

## Keys

`engine/prism/game/src/keys.rs` decides what each key does and lists the keys for players. The page keeps the cell that the keyboard marked, asks for the same preview as for the mouse, and builds through the same function as a click. The marked cell is presentation and is never saved. See [Playing with the keyboard](UX03_KEYBOARD.md).

## Breakdowns

`Utilities` (`engine/prism/city/src/utilities.rs`) owns the `Health` of each power station and water plant: its condition, and when a crew is done if it broke down. The rules are in `city/src/breakdowns.rs`. `check_utilities` in `city/src/city/breakdowns.rs` applies them every ten ticks, after water flowed, with the use that the last passes report. The passes for power, water and sewage read who is broken and stay the only place that decides what arrives. `City` takes money for crews and overhauls through `Treasury`. Luck comes from the seed of the map, the name and the tick, without a saved random state. See [Breakdowns](UTL05_BREAKDOWNS.md).

## Road bridges

`Roads` (`engine/prism/city/src/roads.rs`) decides where roads can be: on ground where one can build, and on water, where they are bridges and cost more. Nothing keeps that a cell is a bridge. `City::is_bridge` finds it from the road and the water. `Bridges` in `engine/prism/view/src/bridges.rs` makes decks, pillars, arches and cables for the 3D view only. See [Road bridges](BLD06_ROAD_BRIDGES.md).

## Roundabouts

`Junctions` (`engine/prism/city/src/junctions.rs`) owns how each intersection works: stop signs, signals or a roundabout. It decides who enters a roundabout, with `entry_share` for how much traffic gets in. The planner uses the same share for the waits it expects, `obstructions.rs` for the risk of crashes only the kind of control. `City` takes the price through `Treasury`. What the map shows is presentation: `game/src/scene/rides.rs` moves vehicles around the island, and the city does not know about it. See [Roundabouts](TRN03_ROUNDABOUTS.md).

## Crossing priority

MobilityScheduler owns the crossing schedule. Each routed walking or cycling choice reserves intermediate junctions using the controls at departure, with a three-tick stop wait or the next parallel through phase. Identical windows coalesce. TrafficSystem reads the active nodes before moving private cars and charges one delay tick for each step held at the cell boundary. Cars already inside can clear. Travel delays affect actual completion and edge loads. Signals edited after departure affect new reservations. Removing a junction prunes its windows. A kernel invariant checks junction references and expiry. The authoritative checkpoint restores the schedule on rollback.

No rendering input determines priority. Live overlays can still reflect later control edits and other vehicles. Emergency, freight and transit movement systems retain their own rules.

UtilitySystem owns [alternate feeder isolation](UTL10_ALTERNATE_FEEDER_ISOLATION.md) by stable plant ID. It gates alternate exports only, before allocating shared spare generation; primary capacity and road connectivity remain under their existing owners. Inspector controls call the typed simulation command and never write save state directly.

## Municipal operating credit

The municipal operating credit in Budget is derived from the last settlement. It only reads amounts. Economy owns settlement and Treasury owns cash. The query makes no postings and has no checkpoint state.
