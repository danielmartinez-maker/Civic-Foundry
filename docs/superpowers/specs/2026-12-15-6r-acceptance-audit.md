# Phase 6R Acceptance Audit — Economy 2.0

Audit date: 2026-12-15. Branch: `docs/6r-acceptance-audit` from HEAD `36de2a9f`.
Scope: evidence audit only; no `src/` or `tests/` files were changed.
Slices audited: `da2d39b4` (6R.1–6R.3, Save V13), `9e6c31be` (6R.4), `46152310` (6R.5/6R.6);
merges `890513ea`, `a86faacd`, `b6523753`. Sources: roadmap
`docs/wiki/Current-Status-and-Roadmap.md:79-91`; master design
`docs/superpowers/specs/2026-08-24-civic-foundry-2.0-master-design.md:642-718` (6R.1–6R.6
+ acceptance); `docs/ARCHITECTURE.md:234-236`; `docs/SAVE_FORMAT.md:421-451`;
`docs/TESTING.md:356-369`. Implementation is concentrated in
`src/simulation/economy/EconomyScheduler.ts` (562 lines: scheduler +
`FirmAccountsSystem` + `SupplierChoiceSystem` + `EntrepreneurshipSystem`),
`src/simulation/economy/LaborMarketSystem.ts` (`SkilledLaborMarket`), constants in
`src/data/economy.ts:44-158`, live wiring in
`src/simulation/core/SimulationCoreBase.ts:342-363`, save in
`src/save/saveV9.ts:671-716` chained at `src/save/save.ts:62-66` (current envelope is V24,
`0.24.0-signal-timing`). All four systems are live-core only; the frozen V7 oracle has none
of them (asserted in tests). Every defect reported below was reproduced with a throwaway
script outside the repo before being claimed. Statuses: PROVEN = code + meaningful
behavioural test; PARTIAL = code present but a gate is bypassable/weak or only part of the
surface is live; MISSING = no implementing code. File key for tests below is
`tests/economy-integration.test.ts` unless stated.

## Verdict: accept with listed follow-ups

The roadmap's claims (roadmap:82-91) are implemented in the live core with meaningful
tests, and `npm run verify:fast` passes at HEAD (970/970, §4). Acceptance is conditional
on the gate items in §3: the idle-labor figures feeding entrepreneurship mix job-tier fills
with worker-tier supply (F1, reproduced), there is no 6R kernel invariant (F2), and the
firm-accounts restore path accepts states the save format forbids (F3, reproduced). The
master-design surface is wider than the roadmap claims in four places — recipes never
drive production, supplier prices never post to the ledger, vacancies never move wages,
and relocate/automate do not exist (§1, F5, §5).

## 1. Capability evidence

| Capability | Status | Implementing code | Test evidence |
|---|---|---|---|
| 16-sector catalog, data driven (6R.1) | PROVEN | `SECTORS` `src/data/economy.ts:73-90`; 9 `operatesAs:'firm'`, 4 `catalogued`, 2 `civic_institution`, 1 `external_supply` | `6R.1 sector catalog...`:50-63 (recipe/skill shares sum to 1; archetype⇔firm exactly). Wiki says "Ten" run as firms (`Economy-Housing-and-Firms.md:15`); the count is nine (§2.5) |
| V7 archetypes map stably onto supported sectors (6R.1) | PROVEN | `sectorCandidates`/`sectorForFirm` `EconomyScheduler.ts:224-231` (FNV-1a `stableHash`:219-223 over firm id only) | `:58-62` (40 ids per archetype, stable, assembly covers all three of its sectors) |
| Input-output recipes drive production (6R.2) | PARTIAL | Recipes are catalog data (`economy.ts:53-62,73-90`); a repo-wide search finds no reader of `.recipe` outside the freezing helper (`economy.ts:71`). Production still runs the V7 archetype consumes/produces over the 3 commodities (`ProductionSystem.ts:20-37`); sector data reaches accounts/supplier pricing only as price/wage/rent/capex/energy multipliers | `:50-56` asserts shares sum to 1 only. No test produces against a recipe |
| Firms cannot consume inputs they do not possess (master acceptance) | PARTIAL | True for the one archetype commodity: cycles capped by `onHand` (`ProductionSystem.ts:28-34`), retail `remove` clamps (`InventorySystem.ts:38`), cargo dispatch throws when short (`:40-47`). Recipe inputs (`steel_metals`, `machinery`, `labor`, `energy`…) are never consumed at all, so the master rule is vacuous for them | `economy-production.test.ts`:11-24 (no inputs ⇒ no output; wholesale 1:1); `economy-freight-demand.test.ts`:34-55 |
| Firm accounts: cash, debt, P&L lines (6R.3) | PROVEN | `FirmAccountsSystem.settle` `EconomyScheduler.ts:247-290`: revenue, inputs, payroll, rent, utilities, logistics, taxes, interest, capex lines + cash/debt/`cumulativeRevenue`/`cumulativeProfit`/`cycles`; settlement before lifecycle evaluation (`:107-113`) | `:65-83` (loss financed, profit repays debt to zero, counterparty signs, payroll flow exact) |
| Credit limit = 6 payroll cycles + stock value; insolvency closes, debt written off (6R.3) | PARTIAL | Limit `payrollCents(…,6) + cents(inventoryValue)` `:283`, rules `economy.ts:95-102`; `inventoryValue` at base prices `:150`; wind-up `close` `:293-302`; live close reason `insolvent: debt above credit limit` `:109` | `:85-96` (several losing cycles to cross, `debt>creditLimit`, stocked firm survives, write-off >0, ledger 0). The exact boundary (debt == limit solvent, limit+1c insolvent) is untested |
| Save V13 migration: zero balances, no invented history (6R.1–6R.3) | PROVEN | `saveV9.ts:696-701` (`reconcile` opens zero accounts for operating/distressed firms, `EconomyScheduler.ts:310-314`) | `:119-123` (account per active firm, cash/debt/cycles/revenue all 0, ledger 0) |
| Save round-trip + identical continuation; corruption rejected | PARTIAL | V13 layer carried in V24 (`save.ts:66`); `restore` validators + `assertBoundTo` (`EconomyScheduler.ts:375-411`, called `saveV9.ts:713-714`) | `:109-131`: exact round-trip and identical +600-tick continuation through V24; V12 migration. Only three forgeries: unbalanced ledger, `finance` sector, orphan firm. Negative cash, missing account and restore atomicity are broken — §2.4, F3 |
| Labor clears by skill + 40-cell commute, nearest first (6R.4) | PARTIAL | `SkilledLaborMarket.allocateDetailed` `LaborMarketSystem.ts:74-148`: pools by housed band (`SimulationCoreBase.ts:1356-1369`), jobs split by sector mix, exact-tier pass then substitution pass (`:116-117`), distance-sorted pools (`:97-100`), rules `economy.ts:117-124` | `:158-175` (high fills down, low never up, shortage tiers exact); `:177-188` (beyond 40 cells not hired, near pool first, commute exactly 3, deterministic repeat). PARTIAL: `idleBySkill` mixes tiers — reproduced values `{-7,-3,40}` vs true `{0,0,30}` (§2.4, F1) |
| Open jobs reported as skill shortages / out of range | PROVEN | Classification `:131-140` against post-hiring idle-anywhere counts; panel rows `EconomyPanel.ts:28` | `:172` (shortage high/mid exact), `:184` (out-of-reach >0); live panel strings `:199-200`. Both present at once is untested |
| Employment never exceeds supply or jobs (master acceptance) | PARTIAL | `hire` takes `min(open, workers)` `:103-114`; totals reconcile (`:143-147`) | `:173,174,194-198` assert per-tier `employed<=supply` and `<=jobs` — the first is not a theorem: `employed` counts job-tier fills while `supply` counts worker tiers, so high-skill workers filling low jobs give `employed.low=7 > supply.low=0` (reproduced, F1) |
| Vacancies influence wages (master 6R.4) | MISSING | Wages are fixed per sector: `wagePerJob × wageMultiplier × filledJobs` (`EconomyScheduler.ts:117` accrual, `:255` payroll line). No vacancy term exists in `src/simulation/economy/` | Roadmap:86 does not claim it; no test (correctly) asserts it |
| Occupation matching (master 6R.4) | PARTIAL | `SECTOR_OCCUPATION` `economy.ts:112-116` labels each sector; filled jobs counted per occupation (`LaborMarketSystem.ts:130`, panel `EconomyPanel.ts:29`). Workers are matched by skill only — occupation is a reporting label, not a constraint | Live test asserts per-firm views only (`:198`); no occupied-count invariant |
| Founders weigh market gap + idle-skill fit, enter best-fit sector (6R.5) | PARTIAL | `EntrepreneurshipSystem.evaluate` `EconomyScheduler.ts:509-530`, `marketGap`:546-562, `laborFit`:533-543; chosen sector passed to `open` (`:101`, validated `:242`); weights `economy.ts:127-146` | `:236-257` with a stub idle source (hospitality chosen, saturated gap lower, steel chosen, misfit sector refused). PARTIAL: the live idle source is the broken `idleBySkill` (F1), so live sector choice is unproven; wholesale/industrial `marketGap` values untested; `laborFit` double-counts idle workers across tiers (`:539`) |
| Profitable full firms expand, half-empty contract, 0.5×–2× base (6R.5) | PROVEN | `resize` `:418-436`, rules `economy.ts:127-146`; capacity applied in `runLifecycle:110-111`; expansion capex posts to region (`:432-434`) | `:259-276` (expands to cap, vacancies block expansion, contracts to floor, ledger 0 throughout); live bounds `:278-293` |
| Relocate / automate (master 6R.5) | MISSING | Settled: no relocate/automate code in `src/simulation/economy/`; distress/close come from the pre-6R lifecycle + insolvency | Roadmap:88 claims only expand/contract (accurate); §5 Q4 |
| Supplier choice by delivered cost (6R.6) | PARTIAL | `SupplierChoiceSystem` `:461-497`: seller sector price or import `×1.15 + handling` (`economy.ts:149-158`), congested route cost, stock-risk premium; wired into `dispatchWaitingOrders:134`, choice recorded `:139` | `:219-234` unit-level (local wins free-flowing, congestion 400 flips to gateway, dearer local loses, thin stock premium, export = route only). PARTIAL: the price/risk parts never post (§2.4) and no live test asserts a dispatch or a populated `lastSupplier` |
| Congestion measurably alters delivered cost + profitability (master acceptance) | PARTIAL | Delivered cost as above; profitability via logistics accrual `routeCost×0.1` to the destination firm (`:146`) feeding the lifecycle margin, and via choice flips | Only the unit flip (`:227`). No live test ties congestion to a firm margin |
| UI: economy panel + firm inspector | PARTIAL | Panel sector/ledger/labor/capacity rows (`EconomyPanel.ts:20-36`); inspector sector, cash/debt/credit, last cycle, capacity, last supplier, staff-by-skill (`Inspector.ts:238-254`) | Panel rows asserted (`:135-141,199-200,286-287`). No test asserts any inspector 6R line (no `Cash / debt`, `Last supplier` or `Staff by skill` string in `tests/`) |

## 2. Money integrity

### 2.1 Zero-sum by construction

Every firm-ledger mutation goes through the private `transfer(from,to,amount)`
(`EconomyScheduler.ts:441-447`), which subtracts and adds the same amount; a search of
`src/simulation/economy/` finds no other writes to account `cash` or the named `balances`
outside `transfer` and `restore`. Posting paths (all paired, hence zero-sum regardless
of the clamps in §2.4):

- revenue: households (retail) or region (otherwise) → firm (`:262`);
- costs: firm → region (inputs, logistics, capex), households (payroll), landlords
  (rent), utilities, municipal (taxes), lenders (interest) (`:263-266`, counterparty map `:215`);
- financing: lenders → firm on negative cash (`:268-271`), firm → lenders on repayment
  above one payroll buffer (`:273-277`);
- expansion: firm → region (`:432`); wind-up: firm → lenders, remainder → households (`:297-300`).

Account `debt` moves in lock-step with the borrow/repay transfers (`:271,276,298`).
`writtenOff` is a side counter outside the ledger total: on wind-up the unpaid debt is
recorded there and the account deleted, so the lenders named balance keeps its negative
shortfall permanently — the total stays zero, but nobody's balance is made whole.

### 2.2 Integer cents

Ledger-internal amounts are integer cents: `cents()` = `Math.max(0, Math.round(x*100))`
(or 0 if non-finite) at `:213`, applied to every settlement line (`:253-261`); taxes and
interest are rounded integer-cent computations (`:259-260`); expansion cost likewise
(`:429`). `restore` requires safe integers for cash, debt, last lines, flows and
cumulative revenue (`:386-391`). Exceptions, none of which reach the ledger unrounded:
the accrual financials are dollar floats (`BusinessLifecycleSystem.ts:4`), as are
`inventoryValue` (`:150`) and supplier delivered costs (§2.4). Views divide by 100
(`:319-331`).

### 2.3 Kernel invariant — exact scope

There is none. No 6R invariant is registered next to `world-foundation-dimensions`,
`transportation-3r-consistent`, `civic-institutions-consistent` and
`crash-responders-consistent` (`SimulationCoreBase.ts:417-477`) or the 7R/8 invariants
(`SimulationCore.ts:146-184`). `ledgerTotalCents()` (`EconomyScheduler.ts:358-363`) is
checked only inside `restore` (`:395`) and by tests. Money conservation, account-per-active-firm,
non-negative debt/cash and the 0.5×–2× capacity band (master acceptance, master:714-718)
therefore have no periodic enforcement; the restoring validators carry the load (F2, F3).

### 2.4 Clamps, silent drops and reproduced defects (live postings stay zero-sum; restore paths do not)

- `cents()` clamps negative or non-finite inputs to 0 (`:213`) and `transfer` no-ops on
  amount ≤ 0 (`:442`): a negative accrual line would vanish silently. Unreachable from
  `ProductionSystem` (all accruals ≥ 0), so this is a silent-drop hazard, not a live leak.
- **Restore is not atomic (reproduced).** `restore` validates accounts, balances and
  flows into locals and checks the ledger total, then commits (`:396-398`) — but
  `writtenOff`/`insolvencies` are parsed only afterwards (`:399-400`). A snapshot with
  `writtenOff=-5` throws *after* the forged accounts are already installed (script:
  cash committed, `writtenOff` unchanged). Via `hydrateCore` the candidate core is
  discarded, so no partial live state escapes; direct `restore` callers (checkpoint,
  `AuthoritativeTransactionCheckpoint.ts:148`) inherit the broken contract (F3).
- **Negative cash loads, then breaks the ledger (reproduced).** `restore` accepts any
  safe-integer cash (`:387`, no minimum), although `SAVE_FORMAT.md:430` states cash "may
  not stay negative after a settlement" and settlement itself always borrows back to 0
  (`:268-271`). A forged balanced snapshot with `cash=-500, debt=1000` restores cleanly;
  `close()` then repays `min(max(0,cash),debt)=0`, writes the debt off, deletes the
  negative-cash account, and `ledgerTotalCents()` becomes `500 ≠ 0` — permanently,
  with no invariant to catch it (F2/F3).
- **`assertBoundTo` is one-directional (reproduced).** It rejects accounts with no
  active firm or a misfitting sector (`:404-411`) but an active firm with *no* account
  passes vacuously (`view` returns `undefined`; the next `settle` would silently open a
  zero account at `:248`). A forged V24 save can therefore erase a firm's debt history
  and still load (F3).
- **Sync-closed firms orphan their accounts (reproduced, latent).** `FirmSystem.syncEligibleBuildings`
  closes firms on ineligible buildings directly (`FirmSystem.ts:42`); `EconomyScheduler.tick`
  runs it before `runLifecycle` (`:64`) but never winds up the accounts, financials or
  inventories of sync-closed firms — `FirmAccountsSystem.reconcile` (`:310-314`) is called
  only at migration (`saveV9.ts:699`). Script: settle a firm into debt, `sync([])` closes
  it, the account (and its cash/debt) remains and `assertBoundTo` throws — i.e. such a
  state serializes into a save that `hydrateCoreV13` rejects. No current public-API path
  reaches this (both removal paths call `removeBuilding` first,
  `LegacySimulationCoreBase.ts:539,1081`, and `paintZone` cannot rezone an occupied
  cell, `:411-418`), so it is a latent trap for the next removal/status path (F4).
- **Idle-by-skill mixes the two tier axes (reproduced).** `employedBySkill` counts fills
  by *job* tier (`LaborMarketSystem.ts:132`) while `supply` counts workers by *worker*
  tier, and `idleBySkill` subtracts one from the other (`:157`). With 40 high-skill
  workers filling a retail firm's 10 jobs: `supply={0,0,40}`, `employed={7,3,0}` (so
  `employed.low > supply.low`, contradicting the test invariant at
  `economy-integration.test.ts:173,194`), and `idleBySkill={low:-7, mid:-3, high:40}`
  against a true idle of `{0,0,30}`. This feeds live entrepreneurship
  (`SimulationCoreBase.ts:362`): high-skill idle is overstated by exactly the
  overqualified hires, low/mid idle go negative (floored only inside `laborFit`), and
  `laborFit` additionally counts the same idle workers toward several job tiers (`:539`) (F1).
- **Statement profit excludes capex (reproduced).** `profitOf` (`:214`) omits the capex
  line although capex cash posts to the region every cycle (`:261`). One zero-accrual
  cycle for a retail firm: reported profit `-$5.60`, sum of all lines including capex
  `-$6.80`, debt incurred `$6.80` — `cumulativeProfit` overstates retained earnings by
  the capex stream, and expansion capex (added to `last`/`flows` after profit is taken,
  `:282,434`) never reaches `cumulativeProfit` at all. Whether capitalization is intended
  is undocumented (§5 Q5).
- **Ledger tax ≠ lifecycle tax.** `runLifecycle` computes `taxCost` on raw accrual
  revenue for the margin (`:105-106`), but `settle` ignores `values.taxCost` and posts
  `round(revenueCents × rate)` on price-multiplied revenue (`:253,259`) — up to 1.35×
  the margin's tax for automotive. Both are deterministic; they measure different things
  without saying so (F9).
- **Supplier price and risk never post.** Choice uses delivered cost (`:477-486`), but
  the shipment's accounting cost is overwritten with the plain route cost (`:138`) and
  freight events settle revenue/input cost at base `ECONOMY_PRICES`, not the seller's
  sector price or the import price (`:148`). Buyer and seller therefore transact at the
  base price routed through the region in settlement; only the logistics accrual
  (`routeCost×0.1`, `:146`) carries congestion into profit. The wiki discloses the route
  cost part (`Economy-Housing-and-Firms.md:43`); roadmap:114 already defers direct
  firm-to-firm postings (F5).
- Interest is charged on opening debt only (`:260`); same-cycle borrowing is interest-free
  until the next cycle. By construction; stated here so the boundary test in F8 pins it.

### 2.5 Doc/code disagreements (roadmap numbers all agree; wording/scope do not)

- Wiki `Economy-Housing-and-Firms.md:15` "Ten of them run as city firms" vs nine
  `operatesAs:'firm'` sectors (counted in the reproduction script).
- Roadmap:80-81 header "**In progress.** The first slice is implemented in the live core"
  vs roadmap:91 "All six 6R slices are in place" — the header describes slice 1 only.
- `SAVE_FORMAT.md:430` cash "may not stay negative after a settlement" vs `restore`
  accepting negative cash (§2.4).
- Roadmap:86 "workers come from the homes of each income band" vs the undocumented
  distance-0 fallback pool when no residence pools exist (`LaborMarketSystem.ts:83`).
- Master 6R.4 "Vacancies influence wages" (master:702), 6R.5 relocate/automate
  (master:706), 6R.6 "reliability" (master:710): none implemented; the roadmap bullets
  (86-89) are narrower and accurate.
- Wiki:44 "All four are functions of saved state" vs `SupplierChoiceSystem.lastChoice`
  and `SkilledLaborMarket.last` being history-dependent views that reset on load
  (`EconomyScheduler.ts:493-496`, `LaborMarketSystem.ts:159-161`) — display only, but
  not reconstructable from the save.
- `SAVE_FORMAT.md:445` settlement list omits the tax recomputation and capex-excluded
  profit semantics (§2.4).

### 2.6 Determinism

No `Math.random`, `Date.now` or `new Date` appears in `src/simulation/economy/`.
Sector assignment is a pure FNV-1a hash of the firm id (`:219-231`); firm ids come from
the seeded `FirmSystem` counter (`FirmSystem.ts:48-50`). Every iteration that can affect
outcomes is explicitly ordered: firms by id (`FirmSystem.list`), accounts snapshot by
firmId (`:367`), labor pools by id and distance-then-id (`LaborMarketSystem.ts:82,100`),
firms by cashHealth-then-id (`:76`), dispatch orders by priority-then-id (`:129`),
candidates by cost-then-id (`FreightDemandSystem.ts:33`), ledger accounts/lines/tiers by
the fixed `LEDGER_ACCOUNTS`/`STATEMENT_LINES`/`SKILL_TIERS` arrays. The one `Object.keys`
use, inventory collateral (`:150`), sums a fixed three-commodity literal
(`InventorySystem.ts:66`). Residence pools are summed in canonical order before use
(`SimulationCoreBase.ts:1358-1360`). Residual caveat, repo-wide and pre-existing:
ordering uses default-locale `localeCompare` throughout (21 sites in
`src/simulation/economy/`); continuation tests prove same-environment bit-identity, but
the sort of tie-broken ids is not pinned to an invariant collation across runtimes.

## 3. Prioritised follow-ups (one worker each)

- F1 (P1, idle-by-skill): Track hires by *worker* tier in `SkilledLaborMarket.hire`
  (`LaborMarketSystem.ts:103-117`) and derive `idleBySkill` (`:150-158`) and the snapshot
  `employed` counts from worker-tier hires (rename or document the job-tier counts).
  Test: extend `6R.4 labor clears by skill...` in `tests/economy-integration.test.ts`
  with the high-only/retail case — idle must be `{low:0, mid:0, high:30}`, never negative,
  and `sum(idle) == available - employed`; assert the live entrepreneurship path
  (`SimulationCoreBase.ts:362`) receives those values.
- F2 (P1, kernel invariant): Register an `economy-ledger-consistent` invariant with the
  others (`SimulationCoreBase.ts:417-477`, cadence 250): ledger total zero, every active
  firm has exactly one account in a sector fitting its archetype, debt ≥ 0, cash ≥ 0
  after settlement, `jobCapacity` within `[max(1,round(0.5×base)), round(2×base)]` and
  `filledJobs ≤ jobCapacity`. Factor it as a pure validator beside `assertBoundTo`
  (`EconomyScheduler.ts:404-411`); test registration and a passing live cycle in
  `tests/economy-integration.test.ts`.
- F3 (P2, restore hardening): In `FirmAccountsSystem.restore` (`:375-401`) parse
  `writtenOff`/`insolvencies` before committing any field, reject negative cash, and
  make `assertBoundTo` also require an account for every operating/distressed firm.
  Tests: forged V24-envelope cases through `hydrateCore` (negative cash, missing
  account, duplicate firm, fractional debt, `writtenOff=-1`) each throw with the live
  core unchanged, plus a unit restore-atomicity case mirroring the civic-institutions
  one in `tests/save-v9.test.ts`.
- F4 (P2, sync orphan): After `syncEligibleBuildings` in `EconomyScheduler.tick` (`:64`),
  wind up accounts/financials/inventories for firms the sync closed (call the existing
  `reconcile` or mirror `removeBuilding` `:86`). Test: a firm settled into debt whose
  building leaves `occupied()` has its account closed, debt written off, ledger still 0
  and `assertBoundTo` passing.
- F5 (P2, recipes/supplier-price decision): Decide per §5 Q1/Q2. Either (a) wire sector
  recipes into `ProductionSystem` and post delivered-price differences to the ledger
  (new save version per AGENTS.md rule 4 if persisted state changes), or (b) amend
  roadmap:82,89, `SAVE_FORMAT.md:423-451` and the wiki to state recipes are catalog
  multipliers and supplier price affects choice only. Done when `6R.2` production
  consumes a recipe input in a test, or the docs no longer imply it does.
- F6 (P2, performance budget): Add a 6R section to `tests/kernel-performance-evidence.md`
  (currently 0A/3R/4R/7R only): deterministic work counts for one lifecycle tick —
  labor allocations (`firms × pools`), entrepreneurship idle recomputations (the cache
  at `:517` keys on array identity while `runLifecycle` passes a fresh `firms.list()`
  per forming firm at `:97`, so it never hits live; hoist the list or key on tick+ids),
  and pathfinds per dispatched order (`dispatchWaitingOrders` routes every candidate
  then re-routes the winner, `:134-136`). No wall-clock assertions; dated local baseline.
- F7 (P2, checkpoint/derived views): Force a failure on a lifecycle (250) tick in
  `tests/compound-mutation-rollback.test.ts` and deep-equal the full V24 serialize
  (firm accounts settle that tick; current tests fail on cadence-50/other ticks or
  compare V9, which excludes `firmAccounts`). Reset or recompute
  `skilledLabor.latest()`/`supplierChoice.lastChoice` on checkpoint restore
  (`AuthoritativeTransactionCheckpoint.ts:148` restores accounts only), or document the
  ≤50-tick display staleness. Add a live dispatch assertion that `lastSupplier` populates.
- F8 (P3, exact-number tests): In `tests/economy-integration.test.ts` pin: credit-limit
  boundary (== solvent, +1c insolvent, with and without stock collateral); interest
  exactly `round(openingDebt×2%)`; ledger tax `round(revenueCents×rate)`; cash-buffer
  repayment boundary; expansion-buffer boundary (`cash == cost+buffer` expands);
  contraction trigger at `vacancies == ceil(capacity×0.5)`; `marketGap` for wholesale
  and industrial archetypes; supplier risk premium exact values (spare 0 → +1.5/unit,
  spare ≥ 2× → 0); labor shortage and out-of-reach vacancies simultaneously > 0.
- F9 (P3, docs): Fix §2.5 items: wiki "Ten"→nine firm sectors; roadmap 6R header to match
  the all-six claim; document the fallback residence pool, wage independence from
  vacancies, occupation as reporting-only, ledger-vs-lifecycle tax, and the capex/profit
  semantics (or fix per §5 Q5) in `docs/wiki/Economy-Housing-and-Firms.md`,
  `docs/wiki/Current-Status-and-Roadmap.md`, `docs/SAVE_FORMAT.md`. No code change.
- F10 (P2, build/smoke): On a Python+Chromium machine run `npm run verify` and
  `tests/smoke/phase6_smoke.py`; add 6R assertions there (economy panel sector row,
  inspector `Cash / debt` and `Last supplier` lines for an operating firm). Cannot run
  here: Python absent (§4).

## 4. Gate checklist (roadmap:159-161)

| Gate item | Status | Evidence |
|---|---|---|
| Design | PARTIAL | Master 6R.1–6R.6 + acceptance (master:642-718); no per-slice spec/plan docs — slice shape lives in commit messages `da2d39b4, 9e6c31be, 46152310` and SAVE_FORMAT/TESTING/wiki sections |
| Implementation plan | MISSING | No 6R plan under `docs/superpowers/plans/` |
| Tests | PASS | Focused: `economy-integration` 70/70 (14 tests named `6R…`), `economy-firms` 3/3, `economy-lifecycle` 5/5, `economy-production` 5/5, `economy-freight-demand` 3/3, `economy-freight-vehicles` 6/6, `economy-presentation` 5/5, `save-v9` 37/37, `compound-mutation-rollback` 5/5. Full suite in `verify:fast`: 970/970 |
| Typecheck / lint | PASS | `verify:fast` chain including both typechecks and lint exit 0 (§Verification below) |
| Build | NOT VERIFIED HERE | `npm run verify`/`build` need Python (atlas step); Python is not installed in this environment (`python --version` → Microsoft Store stub, `py` unrecognized). Not a code assertion failure |
| Invariants | MISSING | No 6R kernel invariant registered (`SimulationCoreBase.ts:417-477`, `SimulationCore.ts:146-184`); §2.3, F2 |
| Save/load/replay | PASS | V24 envelope round-trips exactly and continues identically (+600 ticks, `economy-integration.test.ts:109-131`; +750 ticks `:278-293`); V12→V13 migration in the same test |
| Corruption | PARTIAL | Rejected: unbalanced ledger, non-firm sector, orphan account (`:125-130`). Accepted-then-broken or accepted-silently: negative cash (§2.4 close breaks total), missing account, non-atomic restore (F3) |
| Transaction checkpoint | PARTIAL | `firmAccounts` captured/restored (`AuthoritativeTransactionCheckpoint.ts:76,148`); no test fails a tick on which settlement ran (F7). Derived labor/supplier views are not checkpointed (display only) |
| Migration fixtures | PARTIAL | V12→V13 migration constructed in-test from `serializeCoreV12` (`:119`); no standalone V13 fixture file (`tests/fixtures/` holds kernel-v7-parity + cpp-migration) |
| Performance budget | MISSING | No 6R section in `tests/kernel-performance-evidence.md` (0A/3R/4R/7R only); unmeasured costs: per-forming-firm idle recomputation (dead cache, §2.6/F6), double routing per dispatch |
| Smoke tests | PARTIAL | `tests/smoke/phase6_smoke.py:105-109,120-125` asserts the pre-6R panel/inspector strings and saveVersion 24 only — no sector, ledger, supplier or labor surface. Not runnable here (no Python/Chromium) (F10) |
| Documentation updates | PASS (wording nits §2.5) | `ARCHITECTURE.md:234-236`, `SAVE_FORMAT.md:421-451`, `TESTING.md:356-369`, roadmap:79-91, wiki Economy page, Glossary Save V13 entry (`Glossary.md:101`) |
| Verification evidence | PASS | `npm run verify:fast` at HEAD `36de2a9f` (before this audit file): full chain exit 0 — cpp ledger/guard/parity/authority, format:check, lint, policy, architecture, both typechecks, `npm test` 970/970 pass, assets:policy pass |

## 5. Open questions for the product owner

- Q1 (recipes): Is the inert recipe catalog acceptable for 6R acceptance as transitional
  data, or must `ProductionSystem` consume/produce recipe inputs before sign-off? If the
  latter, how do named recipe inputs (`steel_metals`, `machinery`, `land`…) map onto
  the three physical commodities?
- Q2 (supplier prices): Should delivered-price differences (sector price vs import
  ×1.15, stock-risk premium) actually post to the ledger — buyer pays seller price, who
  keeps the margin — or is choice-only the intended 6R behaviour? Roadmap:114 already
  defers direct firm-to-firm postings as later tuning; confirm that deferral covers 6R.
- Q3 (wages): Master 6R.4 says vacancies influence wages. Is a vacancy-responsive wage
  multiplier intended for 6R, or dropped in favour of fixed sector multipliers?
- Q4 (relocate/automate): Master 6R.5 lists relocate and automate among firm dynamics.
  Are they acceptance requirements for 6R or accepted as later slices (the roadmap
  bullet does not claim them)?
- Q5 (capex in profit): Is excluding capex from statement/cumulative profit intentional
  capitalization (with no asset recorded), or should profit include capex as an expense?
  Expansion capex currently bypasses `cumulativeProfit` entirely (§2.4).
- Q6 (fallback labor pool): When no housed residents exist, a distance-0 city pool
  supplies the full available workforce (`LaborMarketSystem.ts:83`). Should unhoused
  population supply labor at all, or is the fallback a placeholder to remove?
- Q7 (occupation): Is occupation meant to constrain matching (master "by
  skill/occupation/location"), or is reporting-only acceptable for 6R acceptance?

## 6. Resolution (F1, F3, F4)

Fixed on branch `fix/6r-labor-and-accounts` (from `origin/main` `5d138e2d`), with no
save-version change. Simulation outcomes change only where the audited numbers were
wrong: F1 corrects the idle-skill counts entrepreneurship sees when overqualified
workers fill lower-tier jobs (the economy panel now shows job-tier fills as
`filled/jobs` and worker-tier employment as `employed of supply workers`). F3 only
rejects states settlement can never produce, and F4 affects only the
eligible-building sync closure, which no genuine play path reaches without
`removeBuilding` running first (both building-removal paths — bulldoze and
redevelopment replacement — call it synchronously, `paintZone` cannot rezone an
occupied cell, and a V1 building never leaves `occupied` except by removal; a
public-API test drives those paths, and disabling the sync wind-up leaves it
passing while the direct-sync scheduler test fails). Prism economy fixtures did
not change.

- **F1.** `SkilledLaborMarket.hire` now also counts hires by worker tier. The
  snapshot's `employed` is worker-tier (employed + idle == supply per tier, idle
  never negative) and a new `filled` field carries the job-tier counts.
  `idleBySkill` therefore returns `{0, 0, 30}` for the §2.4 reproduction, and
  entrepreneurship decisions are unchanged where matching needed no substitution
  (pinned by test). The matching rule itself (at-or-below skill, nearest homes
  first, 40-cell commute) is unchanged, as is `laborFit`'s scoring heuristic.
- **F3.** `FirmAccountsSystem.restore` parses and validates everything —
  including `writtenOff` and `insolvencies` — into locals before one commit, so a
  rejected snapshot leaves the previous state untouched. Negative cash is
  rejected (settlement always borrows back to zero in-cycle), and
  `assertBoundTo` now also requires an account for every operating/distressed
  firm. Genuine saves are unaffected: the full suite's strict hydration over
  multi-hundred- and multi-thousand-tick cities with firm closures passes.
- **F4.** All three closure paths — eligible-building sync, `removeBuilding`,
  and lifecycle/insolvency evaluation — now run one `windUpClosedFirm` helper
  that closes the account through the accounts policy, cancels freight and drops
  inventories and accrual financials. Only a firm that had opened counts as a
  business closure (a forming firm was never counted as a formation), on every
  path. A test settles a firm into debt and closes it through each path,
  asserting the account is gone, the debt written off, the ledger still zero and
  `assertBoundTo` passing; a public-API test additionally drives `paintZone` and
  `bulldozeAt` to show genuine play reaches closure only via `removeBuilding`.

F2 (6R kernel invariant) and the remaining §3 follow-ups were not part of this fix.

## Resolution addendum (F2, F6, F7)

Landed on branch `feature/6r-invariants-budget` (from `fix/6r-labor-and-accounts`,
PR #222), again with no save-version change — no persisted state changed, so no new
save version was introduced.

- **F2.** The live core registers the `economy-accounts-consistent` kernel invariant
  every 250 ticks (the lifecycle cadence, after that tick's settlement and
  production clearing) in `SimulationCoreBase.ts`; the frozen V7
  oracle registers nothing. Its pure check `validateEconomyAccounts` in
  `EconomyScheduler.ts` is assembled from the firms list, the firm-accounts snapshot
  and the latest skilled-labor clearing, and throws when the ledger does not balance
  to zero, an operating/distressed firm does not hold exactly one account in a sector
  fitting its archetype (or an account has no operating/distressed firm), cash or debt
  is not a non-negative integer cent amount, a firm's job capacity leaves its
  0.5×–2× archetype band or its filled jobs exceed its capacity, or the labor clearing
  has worker-tier employed above supply (idle = supply − employed would be negative)
  or job-tier filled above jobs in any tier. The labor checks are internal to the
  clearing snapshot, so a clearing from the last production tick remains valid between
  production ticks. Tests corrupt every rule in the validator input, corrupt live
  account state and watch the next due tick fault with rollback, and step a genuine
  city 3,000 ticks without a trip.
- **F7.** `SkilledLaborMarket` and `SupplierChoiceSystem` now expose
  `snapshotDerived`/`restoreDerived`, and the authoritative transaction checkpoint
  captures both derived views beside the firm accounts (they remain unpersisted in
  saves). A rollback test injects a failure into the first production cycle of the
  tick-500 lifecycle tick — after settlement posted and the tick-500 labor clearing
  allocated — and proves the full current save, firm accounts, economy scheduler
  state, derived labor/supplier views, kernel RNG streams and the legacy RNG stream
  all roll back byte-identically, then continue identically to an uninterrupted twin.
  Before this fix the labor clearing survived the rollback (tick-500 clearing in
  place of the tick-450 one); the accounts, economy state and RNG streams already
  rolled back. A direct checkpoint capture/restore test pins the derived views.
- **F6.** `tests/kernel-performance-evidence.md` gains a 6R section and
  `tests/economy-integration.test.ts` a deterministic work-count budget for the
  tick-250 formation and tick-500 settlement+dispatch lifecycle ticks (seed-77
  fixture: 1 firm, 1 residence pool, 2 gateways), observed through wrappers on
  public methods only. Exact counts are pinned with structural ceilings: allocations
  ≤ 1 production + 1 idle recomputation per forming firm (at tick 250: 2 allocations,
  1 idle recomputation), settlements and production cycles per active firm, and
  candidate scorings plus the winner re-route per dispatch (tick 500: 2 scorings,
  3 pathfinds, 1 dispatch). No wall-clock assertion; the local timing baseline is
  informational (medians 8.46 ms / 6.62 ms for the two whole wrapped ticks). Known
  gaps recorded there: the entrepreneurship idle cache still never hits live (a fresh
  firms list is passed per forming firm), so idle recomputes once per forming firm —
  pinned, not fixed, because hoisting one list would change the idle counts later
  forming firms see; labor firms × pools work is proxied by allocation firm-arguments
  × pools; and pathfind counts cover the whole measured tick, corroborated as
  economy routes by the dispatch counters.

The remaining §3 follow-ups (F5 recipes/supplier-price decision, F8 exact-number
tests, F9 docs wording, F10 build/smoke) were not part of this pass.
