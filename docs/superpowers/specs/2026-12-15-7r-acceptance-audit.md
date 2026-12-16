# Phase 7R Acceptance Audit — Real Estate Capitalism

Audit date: 2026-12-15. Branch: `docs/7r-acceptance-audit` from HEAD `8a49874a`.
Scope: evidence audit only; no `src/` or `tests/` files were changed.
Slices audited: `82d585a0` (V14), `90d95051` (V15), `4bbb588a` (V16), `50397bca` (V17),
`f7b55f6c` (V18), `9a374bd8` (V19). Sources: roadmap
`docs/wiki/Current-Status-and-Roadmap.md:94-114`; master design
`docs/superpowers/specs/2026-08-24-civic-foundry-2.0-master-design.md:720-834` (7R.1-7R.9);
`docs/ARCHITECTURE.md:196-218`; `docs/SAVE_FORMAT.md:37-312`.
Implementation is concentrated in `src/simulation/development/PropertyMarketSystem.ts` (1495 lines,
append-folded per slice), constants in `src/data/economy.ts:160-309`, live wiring in
`src/simulation/core/SimulationCoreBase.ts:224-234,771-1027`, save chain in
`src/save/saveV9.ts:605-858` chained at `src/save/save.ts:54-61` (current envelope is V20).
Known open item, per brief and `SAVE_FORMAT.md:175` / roadmap:114: construction finance is
tracked in the development-finance book but is **not posted to the property ledger** on this HEAD;
the rework branch was not audited. Statuses: PROVEN = code + meaningful behavioural test;
PARTIAL = code present but a gate is bypassable/weak or only part of the surface is live;
MISSING = no implementing code. File key for tests below is `tests/economy-integration.test.ts`
unless stated. All `SAVE_FORMAT.md` numbers checked against `economy.ts` constants agree;
disagreements found are wording/scope, listed in §2.4.

## Verdict: accept with listed follow-ups

Every roadmap claim (roadmap:97-112) is implemented in the live core with a behavioural test,
and `npm run verify:fast` passes at HEAD (744/744, §4). Acceptance is conditional on the
gate holes in §3: one award path bypasses safeguards/planning/finance entirely, construction
finance is not yet ledger-posted (already disclosed), and the single kernel invariant is
narrower than the master-design acceptance list (master:827-834).

## 1. Capability evidence

| Capability | Status | Implementing code | Test evidence |
|---|---|---|---|
| Owners registered, kind fixed at first sight (7R.1) | PROVEN | `RealEstateRegistry.registerOwner` `PropertyMarketSystem.ts:365-369` (early return keeps kind); cadence 50 `economy.ts:180`, kernel `SimulationCore.ts:138-145`; registration pass `SimulationCoreBase.ts:826-829` | `7R.1 property transfers...`:330 keeps kind; `7R live city registers every holder...`:353 |
| Owner classification rules (7R.1) | PARTIAL | `classifyOwner` `SimulationCoreBase.ts:806-823`: developer via market, `city`/`municipal*` government, commercial/industrial firm, household vs landlord by owned vs rented (ties household), institutional at units>=40 (`economy.ts:176`). Gap: any other non-`owner:` id defaults to `institutional` (:809), so a firm/investor buyer is never classified firm/household from its id | `7R live city...`:361 asserts `investor:test`→institutional; no test classifies a `firm:` buyer or a government owner |
| Transfer ledger: 1% tax, lender shortfall, seller repays debt, history never replayed (7R.1) | PROVEN | `postTransactions` `:389-420`: price cents :397, tax `economy.ts:178`=0.01 at :398, shortfall financed :399-403, seller debt repaid from proceeds :406-410, sequence-gated :391; `adoptHistory` :381-383; `assertBoundTo` :525-528 enforced at hydrate `saveV9.ts:649` | `7R.1...`:323-347 (debt=cost+tax, resale repays debt, taxes=25, adopted tx posts 0); live `7R live city...`:357-362 |
| Housing units: weighted, type/quality, exactly one state (7R.2) | PROVEN | `residentialUnits` :316-334; 2.5 residents/unit, type by intensity, quality <40/>=75 `economy.ts:167-174`; stock cached per tick `SimulationCoreBase.ts:771-798` | `7R.2 every residential unit...`:306-321 (states sum, unavailable/vacant/type/quality cases) |
| Save V14 migration (zero balances, adopt history) | PROVEN | `saveV9.ts:630-651` (migrate path registers holders via `advanceRealEstate`, adopts latest sequence); restore balance/kind checks :498-522 | `7R live city...`:373-380 (transfers 0, lastPosted 1, zero cash/debt, forged pointer 99 rejected) |
| Rental market: vacancy 8%/3%, premium bounds, 50-tick rent to ledger (7R.3) | PROVEN | `PropertyMarkets.clear` :598-660; vacancy over rented+listed :623-629 with rules `economy.ts:188-196` (cut capped 3%/cycle, raise 2%); rent = rented×posted rent :618-622; posted rent is premium×appraisal via hook `LegacySimulationCoreBase.ts:1272-1275` + `SimulationCoreBase.ts:1023-1027`; first sight records occupancy, collects nothing :606-610 | `7R.3 landlords cut rents...`:394-416 (bounds reached, healthy band holds, rent roll, first-sight collects 0); live :457 |
| For-sale market: asking, offer discount, 90% reservation (7R.4) | PROVEN | asking=appraisal×index×pricePremium :636; offer=asking×(1−0.25×listedShare) :638; price=max(90% asking, offer) :639; rules `economy.ts:197-203`; pricePremium reprices ±1% :650-653 (undocumented in SAVE_FORMAT) | `7R.4 home sales settle...`:418-442 (87.5% offer under 90% reservation settles at 90%, ring cap, listing dropped on demolition) |
| Comparables ring (48) and price index (7R.4) | PARTIAL | ring splice :644, rules `economy.ts:205-209`; index = median sale/appraisal :666-675 bounded 0.6-1.6, but blended toward 1 with weight n/8 when <8 comparables (:672-673) — roadmap:101 `is their median` omits the blend (SAVE_FORMAT:262 discloses it) | `7R.4...`:428-439 asserts the blended value and bounds |
| Save V15 migration (no listings/invented history) | PROVEN | `saveV9.ts:678-693` (empty markets on migrate); restore bounds :703-729 | `7R live markets...`:479-486 (listings 0, first cycle leases+sales=0, forged block rejected); unit forged values :444 |
| Mortgage underwriting: band LTVs, 36% DTI incl. carrying, savings, rate spreads (7R.5) | PROVEN | `underwrite` :772-790; rules `economy.ts:216-232`: LTV 96.5/90/80 (cap 96.5), savings 4/10/30 months, term 360, +0.5% base, +0.75% above 80% LTV, carrying 0.75+0.35+0.4=1.5%/yr; loan cut to DTI twice with rate recompute :783-785 | `7R.5 underwriting...`:500-520 (target LTVs, premium at 90%, DTI cap, savings disqualifies, rate sensitivity, 1.5% carrying) |
| Mortgage fallback, cash purchases, monthly service, exit payoff, owner-cost view (7R.5) | PROVEN | band apportion by owner mix :934-955 + `SimulationCoreBase.ts:840`; upward-only fallback :847-864; service/excess-newest-payoff :814-845; final payment settles rounding :819; `ownerCost` :867-874 shown `Inspector.ts:242-244` | `7R.5 the mortgage book...`:522-554 (fallback, cash at $5M, term-360 full repayment to the cent, newest prepaid); live `7R.5 live city...`:568-595 |
| Save V16 migration (owners debt-free) | PROVEN | `saveV9.ts:719-734`; loan restore checks :903-931 | `7R.5 live city...`:589-594; forged loans :556 |
| Developer pro forma completeness (7R.6) | PARTIAL | `proForma` :1022-1050 (land, demolition+relocation, marked-up/escalated hard cost, site prep, soft, 1.5% fees, solved interest carry, NOI, cap rate, value, loan/equity, DSCR, IRR, equity multiple; keys :1003); tested fields are a subset (demolition is 0 in the fixture). PARTIAL because book schedule/delay never drives physical construction — V7 schedule stands (SAVE_FORMAT:175) | `7R.6 a financed project...`:612-630 (line items sum, loan+equity, terms); note scheduleTicks asserted = V7 ticks :629 |
| Lenders: LTC/coverage/exposure, cheapest accepting, stretch equity (7R.7) | PROVEN | terms `economy.ts:245-249` (pension 75%/1.2×/1.8%/$8M, regional 75%/1.25×/2.2%/$4M, community 65%/1.3×/3%/$1.5M) match SAVE_FORMAT:161-163; sorted by spread :1101, coverage :1104, exposure :1105 (book :1077-1081), equity/stretch :1103,1107-1110; live leverage capped 75% `SimulationCoreBase.ts:991` | `7R.7 lenders refuse...`:632-648 (thin coverage refused, no-equity refused, exposure moves loans to costlier lender) |
| Contractors/crews and construction boom 60% (7R.7) | PARTIAL | crews/markups `economy.ts:250-254` (4/8%, 6/6%, 8/7%); `crewsFor` ceil($100k) clamp 1-8 :1006-1009 **on pre-markup hard cost** (:1090); cheapest with free crews :1092-1098; boom :1012-1016 (escalation ≤30% quadratic, delay ≤50% linear above 60% incl. candidate crews :1091). PARTIAL: a no-crew award is *counted* deferred but the award itself is cancelled (full equity recovery) `SimulationCoreBase.ts:1017`, and delayTicks never reach the physical schedule | `7R.7 a construction boom...`:650-682 (5 of 8 admitted, escalation/delay >0, crews free at completion, close-out, forged lender/loan/counts) |
| Construction finance posted to property ledger (7R.6) | MISSING (known) | `DevelopmentFinanceBook` holds pro formas in dollars; `underwrite` takes no ledger (:1084) and no posting exists on this HEAD; disclosed SAVE_FORMAT:175, roadmap:114 | No test asserts a ledger posting for construction loans (correctly — none exists) |
| Save V17 migration (no invented pro formas) | PROVEN | `saveV9.ts:761-776`; restore :1158-1197 | `7R.6/7R.7 live awards...`:704-708 (admitted=0 after migrate); forged book :674-681 |
| Planning stages, variance, admin approval, policies, lapse, use-once (7R.8) | PARTIAL | `PlanningPipeline.file` :1248-1264, durations `economy.ts:287-294` (concept 5, zoning 10, variance 60, review 30, permit 10, validity 500; by-right medium/medium/high); `needsVariance` :1226-1229 (density bonus ⇒ residential by-right); stageAt :1363-1369; gate `SimulationCoreBase.ts:979-985`; consume-on-close :1281-1288. PARTIAL: expiry sweep runs only inside award admission (:963), so lapsed permits are counted lazily, not at tick validity | `7R.8 projects pass...`:719-737 (stage order, permit timing, throws pre-permit); `7R.8 variances...`:739-764 (variance/admin/policy/lapse, forged keys/counts); live `7R.8 live awards...`:766 |
| Award gate completeness (7R.6-7R.9 master acceptance: constraints cannot be exceeded) | PARTIAL | Live override `SimulationCoreBase.ts:959-1021` runs safeguards→planning→finance in order, **but** `if (!opportunity \|\| !developer) admitted.push(award)` (:969-972) bypasses all three gates with construction proceeding; the V7 oracle admits all by design (`LegacySimulationCoreBase.ts:638-644`) | `7R.8 live awards...`:769-775 heats the gate for matched awards; no test exercises the unmatched-opportunity bypass |
| Redevelopment safeguards: relocation, lower-income, net-loss (7R.9) | PROVEN | `redevelopmentBlock` :1403-1411 in order, coverage 1.0 `economy.ts:305`; live inputs `displacementCheck` `SimulationCoreBase.ts:926-957` (open=listed/vacant elsewhere :938; affordable=listed rent ≤ lower-income burden :933,939-940; protection policy :954, default 0.90 `DevelopmentPolicySystem.ts:22`); blocks cancel full-recovery :975-978 | `7R.9 redevelopment safeguards check...`:801-813 (each block in turn, policy scaling, vacant passes); live `7R.9 live displacement...`:845; `redevelopment-core-integration.test.ts:55-88` |
| Settlement: 3 months rent, 110% buyout, mortgage payoff, 24 cases (7R.9) | PROVEN | `settle` :1439-1452 (assistance :1441, buyout :1442, `payHouseholds` :1443, `MortgageBook.payOffBuilding` :883-892 gated on owners>0 :1444, ring 24 :1446); called only after planning+finance admit `SimulationCoreBase.ts:994-1013`; inspector `Inspector.ts:261` | `7R.9 displaced renters...`:815-843 (amounts to the cent, loans repaid, ring kept, forged records); live settle asserted :83-87 of redevelopment-core test |
| Save V18/V19 migrations (no applications/cases) | PROVEN | `saveV9.ts:802-817` and :843-858; restores :1327-1360, :1472-1494 | Live tests :788-791, :867-870; unit forgeds :758-763, :839-842. V19→V20 chain carries all fields `save.ts:58` |

## 2. Money integrity

### 2.1 Zero-sum by construction

Every property-ledger mutation goes through the private `move(from,to,amount)`
(`PropertyMarketSystem.ts:530-536`), which subtracts and adds the same amount; a repository-wide
search finds no other writes to owner `cash` or named `balances` outside `move` and `restore`.
Posting paths (all paired, hence zero-sum regardless of clamps below):

- transfers: lenders→buyer shortfall, buyer→seller price, buyer→municipal tax, seller→lenders
  repayment (:400-410);
- rent/sales: households→owner, then owner→lenders debt repayment (:426-435, callers :620,:642);
- mortgages: lenders→households on origination (:857), households→lenders on service,
  excess payoff and building payoff (:821,:836,:886);
- redevelopment: lenders→developer shortfall then developer→households (:441-451,:1443).

Owner `debt` is a separate record updated in lock-step with the matching `move` (:402,:409,:433,
:448); no invariant ties `debt` back to the `lenders` balance, but no path changes one without
the other. The named `households`/`lenders` accounts may go negative by design (abstract
counterparties; restore accepts negative named balances :511).

### 2.2 Integer cents

Ledger-internal amounts are integer cents: conversions `Math.round(dollars*100)` at :397
(transfer price), :618 (rent), :640 (sale price/unit), :855/:858 (mortgage principal/payment),
:1441-1442 (assistance/buyouts); tax/interest are rounded integer-cent computations (:398,:817);
all `move` callers round via `Math.max(0,Math.round(amount))` (:429,:444,:455,:459).
Restore validators require safe integers for cash/debt/balances (:499-511), market counts and
amounts (:705-707), mortgage loans (:904-918) and redevelopment counts (:1473-1476).
Exceptions, both disclosed: source property transactions carry dollar floats
(`PropertyMarketSystem.ts:198-203`, converted only at posting :397), and development-finance
pro formas are dollar floats that never reach the ledger (`economy.ts` SAVE_FORMAT:138;
`proForma` :1022-1050).

### 2.3 Kernel invariant — exact scope

Registered `real-estate-units-and-ledger` at `SimulationCore.ts:146-150`, cadence 50 ticks.
`assertRealEstate` (:187-193) checks exactly two things: (1) for every residential stock,
the six state counts are integers ≥0 summing to `units`; (2)
`realEstate.ledgerTotalCents()===0` (sum of named balances + owner cash, :479-485).
It does **not** check mortgage balances vs principal or vs owned homes, integer-cent-ness,
aggregate crew/exposure caps, planning stage order, or `lastPostedTransaction` bound
(the last is checked only at V14 hydrate, `saveV9.ts:649`). Point (1) is largely tautological
— `residentialUnits` constructs states to sum — but guards future edits. There is no 7R
invariant for slices 2-6; their restoring validators carry the load (see F5).

### 2.4 Clamps and silent drops (all preserve ledger zero-sum; counters may diverge)

- `move` no-ops on amount ≤0 (:531); every public entry pre-clamps with `Math.max(0,Math.round(...))`:
  transfer price :397 (negative price→0, unreachable via upstream validation :267), rent/sale
  collection :429, households payment :444, lend/repay :455,:459.
- Debt repayment is capped, not forgiven: `repay=min(debt,max(0,cash))` :406 (transfers) and
  :430 (collections). If cash is ≤0 the debt simply survives; cash is retained either way.
  Live flows cannot drive owner cash negative (shortfalls are financed :399,:445), but restore
  accepts negative cash (:508), so a forged save can carry a permanently unpayable tail.
- Ownerless buildings: rent is neither collected nor counted when `ownerId` is undefined
  (:619-622), but a sale with no owner still records comparables, `saleVolume` and
  `homesSold` while no proceeds move (:642-648) — counters diverge from ledger proceeds,
  and the mortgage book still finances the sale (:647 returns it regardless).
  Non-positive rent is likewise dropped uncounted (:618-622).
- Mortgage underwriting: `affordablePayment=max(0,...)` :779 and loan clamp :785 can yield a
  zero loan; a qualified zero-loan buyer `break`s the band loop (:856) and is counted as a cash
  purchase (:863) without trying higher bands. Payment is floored at 1 cent (:858).
- Mortgage service can negative-amortize on a forged/restored loan: `principal=payment-interest`
  (:820) goes negative when payment<interest, growing `balance` above `principal`; the loan then
  fails its own restore check (`balance<=principal` :918) on next load. Unreachable from
  `underwrite`-generated loans (payment covers first-month interest by construction).
- Redevelopment settlement records assistance/buyouts unclamped (:1445,:1450-1451) while the
  actual payment is clamped at :444; a negative posted rent would store negative case amounts
  that restore then rejects (`count>=0` :1474). Unreachable with positive tenure rents.
- Pro-forma clamps (dollars, unposted): equity multiple floored at 0 (:1046), DSCR capped 999
  (:1049); `restore` accepts negative line items other than the loan bound (:1183-1186).

### 2.5 Doc/code disagreements (numbers all agree; wording/scope do not)

- Roadmap:101 price index "is their median" vs <8-comparable blend to appraisal (:672-673).
- SAVE_FORMAT:268 says the migration first cycle "posts rents at appraisal"; code collects
  nothing on first sight (:606-610) — TESTING.md:277 states the code behaviour correctly.
- Roadmap:106 "awards are deferred" when crews run out vs code cancelling the award (:1017).
- Roadmap:105/108 "every award/project" vs the unmatched-opportunity bypass (:969-972) and
  migrated projects under way (SAVE_FORMAT:120,180 disclose the latter).
- Roadmap:106 delay "schedules stretch" vs physical schedule unchanged (SAVE_FORMAT:175).
- SAVE_FORMAT:292-296 owner-kind bullets omit the non-`owner:`→institutional fallback (:809)
  and tie-to-household rule (:821).

## 3. Prioritised follow-ups (one worker each)

- F1 (P1, gate hole): Close the `!opportunity || !developer` bypass at
  `SimulationCoreBase.ts:969-972` (cancel with full recovery, or log-and-admit deliberately).
  Test: extend `7R.8 live awards...` in `tests/economy-integration.test.ts` with an award whose
  opportunity lookup misses; assert no construction and no settled displacement case.
- F2 (P1, known open): Post construction finance to the property ledger (in progress per brief
  on `feature/7r-construction-finance-v22`; coordinate, do not duplicate). Files:
  `DevelopmentFinanceBook`/`RealEstateRegistry` in `PropertyMarketSystem.ts`, wiring in
  `SimulationCoreBase.ts:986-993`, new save version per AGENTS.md rule 4. Done when a financed
  project's loan/equity movements keep `ledgerTotalCents()===0` in a live test.
- F3 (P1, invariant/restore): Add aggregate checks — in `DevelopmentFinanceBook.restore`
  (:1158-1197) reject snapshots whose summed crews per contractor or exposure per lender exceed
  caps; in `MortgageBook.restore` (:918) require `payment` to cover first-month interest;
  optionally extend `assertRealEstate` (`SimulationCore.ts:187-193`) with
  balance≤principal and loans≤owned-homes. Tests: forged-snapshot cases beside
  `7R.7 a construction boom...`:674-681 and `7R.5 mortgage snapshots...`:556-566.
- F4 (P1, counter divergence): In `PropertyMarkets.clear` (:619-648) either register/collect for
  ownerless buildings or gate comparables/`saleVolume`/`homesSold` on an actual collection;
  clamp `settle` records to the clamped payment (:1441-1451). Test: `clear` with
  `ownerId: undefined` asserting saleVolume equals ledger proceeds moved.
- F5 (P2, classification): Replace the non-`owner:`→institutional fallback (`:809`) with
  prefix/id-derived kinds (firm:, investor:, landlord:) recorded at first registration.
  Test: cases in `7R.1 property transfers...` for firm/investor/government buyers.
- F6 (P2, planning lapse): Sweep expired permits on the 50-tick registry cadence
  (`SimulationCoreBase.ts:826-843`) instead of only at award admission (:963; `PlanningPipeline.sweep`
  :1267-1273). Test: permit lapses and `expired` increments with no intervening awards.
- F7 (P2, perf budget): Record a 7R budget in `tests/kernel-performance-evidence.md` (currently
  Phase 0A only, :1): no wall-clock assert; record local baseline for the 50-tick
  registry/markets/mortgage pass on the boundary-connected city fixture used at
  `economy-integration.test.ts:349,457,568`.
- F8 (P2, smokes/build): On a Python-equipped environment run `npm run verify` (build) and
  `verify:full`; add 7R assertions to `tests/smoke/phase6_smoke.py` (already bumps to V20 at
  :120-153) reading the housing panel totals after stepping. Cannot run here: Python absent (§4).
- F9 (P3, docs): Fix the six wording items in §2.5 in `docs/SAVE_FORMAT.md`,
  `docs/wiki/Current-Status-and-Roadmap.md` and `docs/ARCHITECTURE.md:218`; no code change.

## 4. Gate checklist (roadmap:158)

| Gate item | Status | Evidence |
|---|---|---|
| Design | PARTIAL | Master 7R.1-7R.9 + acceptance (master:720-834); no per-slice spec/plan docs — slice shape lives in commit messages `82d585a0..9a374bd8` and SAVE_FORMAT/TESTING sections |
| Tests | PASS | Focused (economy-integration + redevelopment-core + compound-mutation-rollback): 45/45 pass. Full `npm test`: 744/744 (inside verify:fast) |
| Typecheck / lint | PASS | `verify:fast` chain incl. `typecheck`, `typecheck:tests`, `lint` exit 0 (below) |
| Build | NOT VERIFIED HERE | `npm run verify`/`build` need Python (atlas step); Python is not installed in this environment (`python --version` → not found). Not a code assertion failure |
| Invariants | PARTIAL | `real-estate-units-and-ledger` registered and passing every 50 ticks (`SimulationCore.ts:146-193`), scope limited to §2.3; slices 2-6 have restore-time validators only |
| Save/load/replay | PASS | Every slice's live test round-trips the V20 envelope and continues identically (300-600 ticks) and migrates from its predecessor: V13→V14 :374, V14→V15 :479, V15→V16 :589, V16→V17 :704, V17→V18 :788, V18→V19 :867 (tests/economy-integration.test.ts). Chain `save.ts:54-61` |
| Corruption | PASS | Per-book forged snapshots: ledger unbalanced/kind/pointer-ahead :342-346,:379-380; markets premium/index/fraction :449-454; mortgages balance/id/band :560-565; finance lender/loan/counts :676-681; planning tick/key/counts :758-763; redevelopment negative/counts :839-842; plus live hydrate type-forgeries per slice |
| Transaction checkpoint | PARTIAL | All six books captured/restored (`AuthoritativeTransactionCheckpoint.ts:77-82,148-153`); generic rollback test deep-equals the whole V20 serialize (:105-112 of compound-mutation-rollback.test.ts) but no test forces failure on a tick where the 7R registry pass ran |
| Performance budget | PARTIAL | No 7R budget recorded; `tests/kernel-performance-evidence.md:1` is Phase 0A only. Mitigations present: per-tick unit-stock cache (`SimulationCoreBase.ts:772,796`), 50-tick cadence; `postTransactions` re-maps all transactions each cycle (:391) — unbounded-history cost, unmeasured |
| Smoke tests | PARTIAL | Python unavailable here so smokes cannot run; `phase6_smoke.py:120-153`/`urban_fabric_smoke.py:133-134` assert only saveVersion/gameVersion 20 — no 7R surface (panel/inspector) is smoke-checked. Needs a Python-equipped run (F8) |
| Documentation | PASS (wording nits §2.5) | ARCHITECTURE:196-218, SAVE_FORMAT:37-312, TESTING:202-289 per-slice acceptance, roadmap:94-114, Glossary Save V15/V17/V19 entries (:77-85) |
| Verification evidence | PASS | `npm run verify:fast` at HEAD `8a49874a` (before this audit file): full chain exit 0 — cpp ledger/guard/parity/authority, format:check, lint, policy, architecture, both typechecks, `npm test` 744/744 pass, assets:policy pass |

## 5. Resolution (follow-up pass on Save V24)

Re-verified against origin/main at Save V24 before changing anything. Most findings were
already closed by merged PRs; those are recorded here instead of being redone. No save
version changed in this pass.

| Finding | Outcome | Commit / evidence |
|---|---|---|
| F1 (P1 gate hole) | Already resolved | `830d6a77` (PR #167) cancels an unmatched award with full recovery; live test in `7R.8 live awards with no matching opportunity or developer...`. Re-verified in current `admitDevelopmentAwards`. |
| F2 (P1 construction finance posting) | Already resolved | PR #185 (`e86f226a`, Save V22 ledger posting) and PR #189 (`91740513`, settle at release in the release tick). |
| F3 (P1 aggregate restore checks) | Fixed in this pass | `36eba1fd`: `DevelopmentFinanceBook.restore` rejects overlapping crews past a contractor's capacity at any start tick and summed loans past a lender's exposure limit; `MortgageBook.restore` rejects a payment below the first month's interest on principal. Crew capacity is interval-aware (checked per start tick over projects then under way), because disjoint projects admitted after earlier ones complete legitimately sum past one cap inside a single snapshot — the boom test's own snapshot is such a case. The optional kernel-invariant extension was not taken: balance ≤ principal is already restore-enforced, and loans ≤ owned homes can be transiently false between residency changes and the payoff cycle that corrects it, so it stays a cycle rule, not an invariant. |
| F4 (P1 counter divergence) | Already resolved | `63b2443d` (PR #190): sale counters/comparables gated on actual collection; `settle` records the clamped payment. |
| F5 (P2 owner classification) | Already resolved | PR #193 (`1c3bd296`): `classifyOwner` derives kinds from id prefixes (`firm:`, `investor:`, `landlord:`, …); unknown prefixes throw. |
| F6 (P2 permit lapse sweep) | Already resolved | `676fa69d` (PR #190): `advanceRealEstate` sweeps expired permits every registry pass. |
| F7 (P2 performance budget) | Already resolved | `27fd2e34` (PR #187): deterministic 7R work-count budget recorded in `tests/kernel-performance-evidence.md`. |
| F8 (P2 smokes/build) | Partially addressed in this pass | `f47bb6ec` adds 7R housing-panel assertions to `tests/smoke/phase6_smoke.py`. Still not run: this environment has no Python interpreter, so `npm run verify` / `verify:full` execution remains pending on a Python-equipped environment. |
| F9 (P3 doc wording) | Already resolved | `647c84be` (PR #193) fixes the six §2.5 items; `8d3ad6c3` (PR #196) sweeps the remaining stale claims after V22. This pass adds the F3 restore rules to `ARCHITECTURE.md`, `SAVE_FORMAT.md`, `TESTING.md` and the roadmap 7R entry. |
