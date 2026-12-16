# Current Status & Roadmap

[← Wiki Home](Home.md)

## Accepted foundation

### Phase 0A — Kernel Skeleton & Deterministic Scheduling
**Implemented.** Establishes deterministic orchestration, ordering, clock infrastructure, RNG streams, events, invariants, snapshots, and compatibility scheduling.

### Phase 1R — World Foundation 2.0
**Implemented.** Adds the canonical physical world: irregular geography, terrain and engineering properties, groundwater, hydrology, flooding, deterministic generation, spatial indexes, terrain-aware costs, Save V8, and the legacy terrain compatibility adapter.

### Phase 2R — Urban Fabric 2.0
**Implemented.** Adds canonical cadastral parcels, dimensional zoning, buildable envelopes, `BuildingV2`, mixed-use massing, lifecycle, renovation/adaptive reuse, highest-and-best-use analysis, property market, site assembly, parcel mutation, cross-domain mutation coordination, and Save V9.

### Phase 3R — Transportation Engine 2.0
**Implemented; acceptance review pending.** See the [Phase 3R acceptance audit](../superpowers/specs/2026-12-15-3r-acceptance-audit.md). The 3R runtime is the routing authority for the live 3R core. It covers:

- lane-level network authority projected from roads;
- turn movements, and stop or signal intersection control with per-junction configurable signal timing (cycle, phase splits and offset; Save V24) and movement-aware queues;
- dynamic routing with a cost epoch that invalidates on topology or cost change;
- generalized travel cost for car versus transit;
- an explicit parking inventory (3R.6): curb, lot and garage spaces with regulation, price, occupancy, dwell and cruising penalty, where scarcity removes the car option or raises its cost; off-street lots and garages always charge at least the low base rate and retail shop curb parking is metered, so the meter rate reaches lot-only and mall destinations, while low/medium residential and industrial curb parking stays free and high-intensity residential curb parking is permit-priced; curb regulation is also player-settable per street segment in the Inspector (`setCurbRegulationAt`, Save V25) — free, metered, permit, no parking, time-limited or loading for that segment's spaces, with reset to the derived default;
- live crash generation (3R.7): crash odds respond to volume, speed, junction geometry, control type and wet weather — the crash formula also carries a pavement-condition factor, but every live segment is currently fed the constant 1 until road wear is simulated, so pavement condition does not yet affect live odds; crashes cut capacity, close segments when severe, and dispatch exactly one police or medical responder to the crash roadway itself — the incident and its job carry the explicit target (crash id, segment, anchor node, lanes) recorded at creation (Save V23), the incident record is anchored to the nearest occupied building at any distance, a crash that cannot be dispatched at creation (no occupied building anywhere, or no roadway anchor) is recorded as a failed (unanswered) incident outcome rather than silently dropped, and a job no station can take waits and retries on the 10-tick service-loop cadence until its crash record ages out (at most `min(6, 1 + floor(segments/40))` active crashes; duration plus the 300-tick crash history) and it resolves failed — shortening the disruption by the responder's scene time on arrival, and cancelling cleanly with the vehicle recalled home if the roadway is demolished;
- Save V10 (now carried forward inside the head envelope written by `serializeCore` in `src/save/save.ts`).

The frozen V7 compatibility oracle keeps the legacy behavior.

Known gaps:

- Weather is a deterministic synthetic wet/dry window, not a climate system.
- Road wear is not simulated: segment pavement condition is modelled in the crash formula but fed a constant (1) by the live legacy projection, so it does not affect crash odds. Wiring a persisted road-condition/wear value into the projection is future work.
- Players can switch any intersection of three or more roads between stop and signal control (Traffic signal tool, `S`) and set a citywide parking meter rate (City drawer). An all-way stop serves about half of one lane's saturation flow, shared across its queued approaches, so busy junctions need signals. Signal timing (cycle, splits, offsets) is per-junction configurable through the typed core command (`setIntersectionSignalTiming`, defaulting to the original 80-tick cycle), is shown in the Inspector, and can be edited there for an inspected signal junction (cycle length, the four phase durations and offset, with reset to the default) — invalid values are rejected by the simulation with its reason shown. Curb regulation is likewise per-street-segment editable in the Inspector for an inspected parking-legal segment (free, metered, permit, no parking, time-limited or loading, with reset to each fronting building's derived regulation) through the typed core command (`setCurbRegulationAt`) — its prices and legal-space effects flow only through the parking inventory, and arterial segments, which carry no curb spaces, take no override.

### Desktop GPU Runtime
**Implemented.** PixiJS 8/WebGL is the production world-rendering path, hosted locally by Electron for Windows desktop. Browser remains a development and smoke-test target.

## Transitional gameplay domains

The current playable baseline still includes road graphs, traffic, transit, taxation, treasury, utilities, firms, production, inventories, freight, housing affordability, relocation, service facilities, emergency/service vehicles, incidents, budgets, and neighborhood quality.

These systems are real and playable but several remain **Transitional** because later 2.0 phases will deepen or replace their authority.

### Phase 4R — Civic Institutions
**Implemented; acceptance review pending.** Facility operations (4R.1), healthcare intake (4R.2), school classrooms (4R.3), the emergency dispatch chain (4R.4) and linked waste logistics (4R.5). `CivicInstitutionSystem` turns each service facility into an operating institution in the live core:

- every facility has a real headcount, a building condition and a fleet condition; a newly opened facility starts with an opening crew of half its required staff;
- staff are hired once per 25-tick shift toward a target set by department funding and the city's ability to pay, at most 3 per shift, from unemployed residents plus a regional commuter allowance of half the required staff;
- capacity, vehicles in service and dispatch turnaround all come from staffing and condition, so a facility with no staff serves no one and sends no vehicles;
- each vehicle needs a crew, and a fleet worn below 40% condition takes half its vehicles (rounded down) off the road;
- maintenance spending follows department funding, so under-funding wears buildings and fleets down over time;
- dispatch assigns only idle, crewed vehicles, so one unit is never booked for two incidents;
- hospitals (80 beds, 40 staff, three ambulances) join clinics in healthcare;
- an ambulance that returns to its clinic or hospital hands its patient to intake; walk-ins arrive each shift in proportion to residents; patients take a staffed bed when one is free, wait first come first served when none is, and leave untreated after 240 ticks, though a patient who reaches 240 ticks while a bed is free is admitted; the wait penalty uses a smoothed recent wait, and long waits cut the healthcare outcome score by up to half;
- emergency calls run an explicit chain: the most severe waiting call takes the next free unit; time on scene grows with severity and shrinks with crew strength; an ambulance's return leg carries its patient to intake; and each emergency unit restocks at base (turnaround scaled by crew strength and fleet condition) before it can be booked again — waste trucks are exempt and keep the legacy loading model, returning to service at once after unloading;
- waste is a linked logistics chain: each truck unloads at its own depot or recycling center, which processes only its own queue at its staffed rate; a waste depot fills a finite landfill of 150,000 units; recycling diverts 60% and its residue is hauled (6 units per tick) to the depot with the most room; a full depot hauls its new intake to other depots, and with nowhere to go the waste stays in the backlog;
- a school's capacity is 32 per staffed classroom scaled by building condition, with design seats setting the classroom count at 24 each; crowded classes lower teaching quality, which scales the education score;
- the facility inspector shows staff, condition, vehicles in service, the current bottleneck and the job queue;
- Save V11, which seeds pre-4R facilities fully staffed.

Known gaps:

- Civic staff are drawn from the unemployed pool but are not yet counted in the employment statistics.
- Graduation and attainment are not tracked yet, and waste routing is still on the legacy formulas.

## Next major phase

### 5R — Mobility & Transit
**In progress.** Five slices are implemented in the live core. See the [Phase 5R evidence audit](../superpowers/specs/2026-12-15-5r-evidence-audit.md) for the implemented-slice verdict and the remaining gap list:

- Depots and fleet (5R.4): bus depots and rail yards store owned vehicle units and maintain them in bays. A finite regional contract operator covers early service at 1.5× operating cost.
- Scheduled operations (5R.3): runs follow a timetable. A run without a free unit departs late, and one more than a headway late is missed, so lateness carries between runs. Arrival lateness, on-time share and bunching are tracked, and on-time vehicles hold to restore the headway. Enabling or disabling a line re-anchors its dispatch ledger in the toggle call itself, so a save taken right after the toggle loads and continues identically; this needed no save-format change, and older saves with a stale dispatch tick continue exactly as they did.
- Save V12 migrates existing lines to contract-operated service plans.

- Traveler utility and active modes (5R.1, 5R.2): each trip is split into weighted segments by the income bands housed at its origin, by car access (55%, 85% and 95% car ownership for lower, middle and upper incomes) and into a 6% reduced-mobility share. Lower incomes weigh fares, fuel and parking four times as heavily as upper incomes. Each segment picks the cheapest of car, transit, walking (up to 12 cells, or 4 with reduced mobility) and cycling (up to 40 cells, not with reduced mobility). Reduced-mobility riders weigh waits, crowding, transfers and access walks more heavily.
- Passenger queues (5R.5): a full vehicle leaves riders on the platform, and each line counts them. Their weight stays in the queue until a later vehicle boards them.
- Integrity (audit follow-ups): the live core registers a `transit-consistent` kernel invariant over fleet, queue, vehicle, operations and fare state, and the transaction-checkpoint tests force a mid-tick failure with a live fleet (units running, queues non-empty, fares accruing) and require byte-identical rollback. Deleting a stop outright now settles in the removal call — waiting cohorts strand (counted as left-behind weight, no fare charged so no refund), legs alighting at or transferring through the stop re-target to the nearest remaining stop, onboard riders alight at the next stop, and vehicles at the stop (or on a line dropping below two stops, which auto-disables) fail through the existing requeue/refund path — so the invariant never sees a dangling stop reference and a save taken right after a deletion loads and continues identically. The same settle (atomic across vehicles, queues, operations and fleet) now also covers rewriting a line's stops through the player's remove-stop/set-route/append commands: vehicles re-base by stop id, a reorder that breaks a moving vehicle's segment settles it dwelling at its destination, and every cohort queued on a line dropping below two stops strands accounted. None of this changed the save format.
- Operations board (presentation only): the Transit dock shows each line's fleet (in service, ready, maintenance, condition), dispatched/missed/failed runs, on-time share, bunching, boardings, fare-versus-cost net, busiest waiting stops and a plain-language health hint, with a network net and worst-line summary. It reads authoritative snapshots through non-creating peek getters and never mutates state.

Still to come: taxi, trolleybus, tram and rail service variants, ferries, and step-free station attributes.

### 6R — Economy 2.0
**In progress.** The first slice is implemented in the live core:

- Sectors and recipes (6R.1, 6R.2): 16 data-driven sectors, each with a skill mix and an input-output recipe. Retail, wholesale, light-industry and assembly firms join the sectors their current goods flows support.
- Firm accounts (6R.3): each firm keeps cash, debt and a profit-and-loss statement. Postings are double-entry transfers in integer cents to households, landlords, utilities, lenders, the municipality and the region, so money is conserved by construction. Lenders finance losses up to a credit limit of six payroll cycles plus the value of the firm's stock. Past that limit the firm is insolvent and closes.
- Save V13 migrates existing firms with zero balances and no invented history.

- Labor market (6R.4): workers come from the homes of each income band as low-, mid- and high-skill labor. They fill jobs at or below their skill within a 40-cell commute, nearest homes first. Open jobs are reported as skill shortages or as out of commuting range.

- Entrepreneurship (6R.5): founders weigh the market gap and the fit of idle local skills, and enter the sector their workers fit best. Profitable, fully staffed firms pay to expand, and half-empty firms contract, within half to twice their base capacity.
- Supplier choice (6R.6): buyers pick the supplier with the lowest delivered price: seller price or import price, plus congested transport and a stock-risk premium.

<- Acceptance-audit fixes (F1/F3/F4): idle-by-skill counts workers in their own tier, so substitution hires reduce the right supply tier and idle never goes negative; firm-account restore is atomic and rejects negative cash and missing accounts; every firm closure path winds the account up. No save-version change — stricter hydration only rejects states settlement can never produce.
- <- Acceptance-audit follow-ups (F2/F6/F7): the live core registers the `economy-accounts-consistent` kernel invariant every 250 ticks (balanced ledger, exactly one fitting account per active firm, non-negative cash/debt, capacity in its band, labor employed within supply and filled within jobs); the transaction checkpoint also restores the derived labor-clearing and supplier-choice views, so a failure late in a lifecycle tick rolls back byte-identically; and a deterministic performance budget counts lifecycle-tick economy/labor work. No save-version change.

All six 6R slices are in place and awaiting the phase acceptance review. Evidence audit: [Phase 6R Acceptance Audit](../superpowers/specs/2026-12-15-6r-acceptance-audit.md).

### 7R — Real Estate Capitalism
**Implemented, awaiting the phase acceptance review.** All slices are in the live core:

- Ownership (7R.1): every parcel holder is a registered owner: household, landlord, developer, firm, institutional investor or government. Property transfers post to a balanced ledger in integer cents: the buyer pays the price and a 1% transfer tax, lenders finance the shortfall, and sellers repay debt from the proceeds.
- Housing units (7R.2): residential buildings hold weighted units by type and quality. Each unit is owner-occupied, rented, listed for rent, listed for sale, vacant or unavailable, and never more than one of these.
- Save V14 registers existing holders with zero balances and adopts past transactions without replaying them.
- Rental market (7R.3): landlords post rents as a premium on the appraisal. They cut it when more than 8% of their rental units sit listed and raise it when fewer than 3% do. Households pay rent into the ledger every 50 ticks.
- For-sale market (7R.4): homes that become owner-occupied sell between the buyer's offer and the seller's reservation price. Sales whose proceeds actually move to a registered owner feed a ring of the last 48 comparables (an ownerless increase feeds no comparable or sale counter), and the city price index is their median sale-to-appraisal ratio, blended toward 1 while there are fewer than eight comparables.
- Save V15 migrates older saves with no listings and invents no leases or sales.
- Mortgages (7R.5): buyers borrow a target loan-to-value for their income band. The loan is cut to keep the housing payment within 36% of income, and the down payment must fit their savings. A buyer turned down gives way to the next band up; a home nobody can finance is bought with cash. Loans are repaid monthly through the property ledger, and a restored loan must pay at least its first month's interest. The inspector shows a building's monthly owner cost as financing, tax, insurance and upkeep.
- Save V16 migrates existing owners debt-free.
- Developer finance (7R.6): every award that reaches financing carries a pro forma. It covers land, demolition, hard and soft costs, fees, interest carry, schedule and lease-up, net operating income, cap rate and value, the debt and equity split, coverage, IRR and equity multiple.
- Lenders and contractors (7R.7): three lenders underwrite construction loans on loan-to-cost, debt-service coverage and exposure. Three contractors supply crews. When crews run out, the attempt is counted as deferred for contractors and the award is cancelled with full capital recovery, leaving the site open to a later bid. Above 60% crew use, costs escalate and the finance schedule stretches; physical construction keeps the V7 schedule. Restored finance snapshots are checked against the crew and exposure caps in aggregate (overlapping crews per contractor, summed loans per lender).
- Save V17 migrates projects under way without inventing pro formas.
- Construction finance in the ledger: each registry pass posts cash draws for the loan net of its interest carry and capitalizes the carry into developer debt, and settling a project when its commitment is released, cancelled or bulldozed repays exactly the balances posted to it in integer cents in that tick, so completion debt equals the pro forma loan and the developer bears the carry. Save V22 persists the posted balances per project; a V21 save migrates them at zero and catches up once.
- Planning and approval (7R.8): every project from the V18 migration on passes concept, a zoning check or variance hearing, planning review and permit before financing closes and construction starts; projects already under way at the migration keep going. Small by-right homes get administrative approval. The density bonus and the permitting reduction policies speed approvals up. Unused permits lapse 500 ticks after they issue and are swept on the 50-tick registry pass even when no new award arrives. An award with no matching opportunity or developer is cancelled with full recovery instead of being admitted past these gates.
- Save V18 migrates with no applications.

- Redevelopment safeguards (7R.9): replacing an occupied residential building needs room elsewhere for every displaced household, affordable rentals for the protected lower-income renters, and no net loss of homes. The developer pays renters three months of rent in relocation aid and buys owners out at 110% of asking, paying off their mortgages. The inspector shows each case.
- Save V19 migrates with no cases.
- Player dashboard: the Housing dock's Real estate & construction finance panel shows development projects by build stage, committed construction loans and drawn construction debt, delay ticks, each lender's exposure against its limit, each contractor's crews against capacity with the 60% boom threshold and current cost escalation, the mortgage book totals, the price index and comparables count, sales and rent counters, the permit pipeline by stage with lapsed permits, and developer cash, debt and construction debt aggregated from the property ledger. It is presentation only over the existing 7R summaries, snapshots and ledger reads.

Later tuning is likely to cover office firms for the catalogued service sectors and direct firm-to-firm postings in the ledger.

### 8 — Households & People
**In progress.** The first slice is implemented in the live core:

- Households (8.1): residents live in weighted household cohorts: young singles, singles, couples, families, single parents, single seniors and senior couples, in each income band's own mix. Households follow the housing system's placements every tick, so their members always equal the housed residents — the residents the housing system actually placed; anyone it could not place (the unplaced) is in no cohort, so members can be fewer than the aggregate population. People are derived by age group, education and activity (school, work, looking for work, retired), and households keep cars by income. Each month households earn, pay living and housing costs, and save or borrow.
- Save V20 forms households from the placed residents when it migrates an older save.
- Life cycle (8.2): each month young singles come of age, singles and couples retire, and grown children leave home to form young households, each move drawn from the households living there at the start of the month. Couples and singles have children, and seniors die. Births and deaths happen in whole people and only where a home has room — including a place freed by a senior death that month, so births still happen in a full city as seniors die — and housing and the population change with them. Graduations are counted. The panel shows life events.
- Save V21 migrates with no life events counted.
- Player dashboard: the Housing dock's Households & People panel shows population, households and unplaced residents, households by the seven types with average size and income-band mix from the cohort registry, age, education and activity structure, total and average savings with debt, cars, and cumulative life events since founding (births, deaths, coming of age, graduations, retirements, leaving home). Monthly life-cycle history is not persisted, so no last-12-months trend exists yet; adding one needs a new save version.
- Travel demand (8.x): household composition drives trips, car access and reduced mobility as a pure derivation over the registry — no new persisted state and no save version change. Workers commute and seniors do not, families and single parents generate escort and school-run shopping trips, car ownership varies by household type within each income band, and reduced mobility follows age. Band averages at the legacy household mix (55/85/95% car ownership, 6% reduced mobility, flat shopping rate) are reproduced exactly, so cities at that mix — and the frozen V7 oracle — travel exactly as before. Demographics now drive travel demand.
- Personhood P1: every housed and unplaced resident has a derived integer person view — dense `person:N` sequences from a citywide largest-remainder apportionment that conserves the population exactly, derived household grouping, exact ages from `birthTick`, and hash-drawn sex/education/status/names — exposed lazily per building through typed core getters and the Inspector's residents list and person card. No new saved state, no authority change and no P1 kernel invariant: the household registry remains the authority for residents (P2 makes persons authoritative at V28+), and assignment, activity plans and per-person health/education state are still to come. Design: [`2026-12-15-personhood-design.md`](../superpowers/specs/2026-12-15-personhood-design.md); plan: [`2026-12-15-personhood-p1-derived-read-model.md`](../superpowers/plans/2026-12-15-personhood-p1-derived-read-model.md).

- Personhood salvage inventory (historical Personhood branches inventoried against Save V26 and Phase 8 authorities): [`2026-12-15-personhood-salvage-inventory.md`](../superpowers/specs/2026-12-15-personhood-salvage-inventory.md).

Still to come, from the Phase 8 design:

- household formation, partnership and separation, and migration in and out of the city, with households rather than the aggregate count as the source of population;
- demographics driving housing, labor and service demand (travel demand landed above);
- posting household savings and debt to the property ledger: household money is currently registry-local shadow balances, never posted to the ledger or the treasury (see Save V20 in `docs/ARCHITECTURE.md`), so it cannot yet drive ledger-backed demand.

3R (Transportation Engine 2.0) and 4R are awaiting their acceptance reviews.

### 9 — Metropolitan Infrastructure Networks
**9.1 water supply implemented (Save V26).** Each water facility produces its catalogue capacity into bounded storage (150 units) every 10 ticks; road-component zones deliver pro-rata in exact integer units with storage buffering deficits and spill over capacity, guarded by the `water-supply-consistent` invariant and the transaction checkpoint, and visible read-only in the facility Inspector. The frozen V7 oracle keeps the legacy lumped model byte-for-byte, and power/landfill still use it in the live core. Spec: [`2026-12-15-phase9-infrastructure-networks-design.md`](../superpowers/specs/2026-12-15-phase9-infrastructure-networks-design.md) (product-owner decisions recorded in §13); first-slice plan: [`2026-12-15-phase9-1-water-supply.md`](../superpowers/plans/2026-12-15-phase9-1-water-supply.md). Known gaps: explicit placeable pipes (Q3 — distribution is implicit in road corridors), terrain-derived source yield (Q5 — fixed catalogue capacity), `BuildingV2`/household/firm demand drivers (Q7 — legacy `waterDemand` kept), tariffs (Q8), and condition/failures/staffing (Q9).

**9.2 wastewater implemented (Save V27).** 80% of delivered water returns as wastewater every 10 ticks, after the water-supply pass in the same tick; road-component zones collect treatment-first into each water facility's bounded pending queue (150 units), treat at catalogue capacity and discharge, conserving integer units exactly, guarded by the `wastewater-consistent` invariant and the transaction checkpoint, and visible read-only in the facility Inspector. Untreated discharge (zone excess beyond treatment + queue space) is reported as a Phase 10 input and affects no ratio, gate or population in 9.2; treated effluent is all discharged (reuse share 0, deferred). Plan: [`2026-12-15-phase9-2-wastewater.md`](../superpowers/plans/2026-12-15-phase9-2-wastewater.md) (product-owner decisions D1–D8 recorded there). Known gaps: discharge/reuse effects (Phase 10), condition/failures/staffing (Q9), and the shared Q3/Q7/Q8 gaps above. Slices 9.3–9.5 (stormwater, electricity, telecommunications) remain design only.

### Personhood — individual residents
**Design approved (GO, 2026-12-15); not yet implemented.** Every resident becomes one persistent person (identity, exact age/life stage, household membership, residence, employment, daily-trip plan), arriving in five slices: P1 a derived, deterministic person read model materialised from today's cohorts (no save or authority change), P2 persons authoritative for household membership and life-cycle events (new save version from V28 — V27 is reserved by Phase 9.2 wastewater — migrating from cohorts by P1's largest-remainder algorithm), P3 per-person employment/commute assignment replacing the 6R worker-tier pools, P4 daily activity plans driving trips, P5 individual needs/health/education. Spec: [`2026-12-15-personhood-design.md`](../superpowers/specs/2026-12-15-personhood-design.md) (reconciles the parked PR #71 plan and mislabelled PR #72 code in §14; open questions with recommendations in §13); first-slice plan: [`2026-12-15-personhood-p1-derived-read-model.md`](../superpowers/plans/2026-12-15-personhood-p1-derived-read-model.md). Today residents remain weighted household cohorts (Save V20/V21): fractional people, derived age/education/status — P1 proves integer persons as a read model before P2 flips authority.

## Long-range sequence

```text
0A  Kernel
1R  World Foundation
2R  Urban Fabric
3R  Transportation Engine
4R  Civic Institutions
5R  Mobility & Transit
6R  Economy
7R  Real Estate Capitalism
8   Households & People
9   Metropolitan Infrastructure Networks
10  Environment & Climate
11  Municipal Government & Finance
12  Politics & Public Opinion
13  Planning Law
14  Construction & Megaprojects
15  Regional Simulation
16  Agglomeration & City Identity
17  Social Outcomes
18  Institutional Decision Systems
19  City Analytics & Explainability
20  Scenarios, Editor, Replay & Modding
```

Later phases may be refined or decomposed before implementation. The sequence is architectural direction, not an implementation claim.

## Phase completion gate

A phase is complete only when applicable design, implementation plan, tests, typecheck/lint/build, invariants, save/load/replay, migration fixtures, performance budget, smoke tests, documentation updates, and verification evidence are complete. Legacy authority is removed only after the replacement is accepted.
