# ECO-03 / 55565: business entry and exit

Civic Foundry already modeled enterprise formation, loss-driven distress, solvency, freight and workforce clearing. This slice fixes the boundary where a new business starts paying those costs and where a failed business leaves its building.

## What players see

The Economy drawer's **Business entry holds** row counts still-standing, occupied buildings that have no current firm and are within the waiting period after an economic closure. **Earliest new application** is when the first hold ends, not a guaranteed opening: normal formation still requires a freight gateway route and a passing formation score. The **Latest economic closure** row gives the recorded reason and tick; building demolition is not an economic failure. A closed firm's building is not demolished or rezoned by this rule.

## Simulation authority and cadence

- `FirmSystem` still owns firm identity, jobs, life-cycle status and closure records. It admits at most one live candidate per eligible occupied building, sorted by building ID. After economic exit it waits two existing 250-tick lifecycle windows (500 ticks), allowing another application at the exact end tick. Recent overlapping exits from older saves cannot shorten the longest applicable hold. Building removals do not start a hold. If rebuilding reuses the lot-derived building ID, a structure finished after the old firm formed does not inherit its hold.
- `EconomyScheduler` reads the roster at the beginning of each lifecycle boundary. Existing operating or distressed firms settle that closing cycle. Newly accepted firms get an account with zero balances and start production in the subsequent same-tick production pass. They cannot accrue a retrospective bill for the time they were still forming.
- An economic exit frees jobs and vacancies before the same-tick labor clearing. The existing wind-up cancels active freight, returns in-transit goods to a surviving source when applicable, clears the closed firm's inventory and closes its ledger account (repaying or writing off debt). The replacement has a new ID, not the former tenant's account or orders. No price, solvency threshold, or market scoring weights were changed.
- New closure records are checked by the existing `economy-accounts-consistent` invariant. Later checks do not reject historical closed records that predate this fix.
- With no live accounts policy the V7 oracle uses its original entry eligibility, settlement ordering and output shape. No native authority changes are made.

## Persistence

Only pre-existing authoritative fields are used: status, closure tick and recorded reason. The wait is a pure simulation-tick calculation; it needs no additional timer or lease store. Save V28 and its historical schema chain are unchanged. UI diagnostics are a read-only projection and neither saved nor part of authoritative transaction state. The same inputs produce the same next firm ID and settlement after save/load.

Inventory spoilage is intentionally still available as a separate slice; no perishable category, new disposal market or displacement model is introduced.

## Seeded parity and cents reconciliation

In the reference city, firm 1 fails from sustained losses at tick 1250. The previous model opens firm 2 at tick 1500, adds one zero-balance account and fills six jobs. The economic hold now keeps that building's business slot empty until its tick-1750 application. In a diagnostic run using the same proposed code but disabling only this hold, the previous account roster and every prior real-estate balance return exactly.

The affected tick-1500 housing rent goes from 4,449,302 to 4,445,016 cents. The same 4,286 cents are no longer received by the landlord and stay with households; recorded development finance, lender balance, and the zero-sum property ledger are unchanged. Prism's initial and tick-1200 projections, and its tick-1500 ledger hash, are unchanged. Only the empty account roster and its aggregate hash change at tick 1500. The two updated Prism economy JSON fixtures correspond exactly to the existing seeded generator; native code was not changed.
