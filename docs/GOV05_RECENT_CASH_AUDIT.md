# GOV-05: recent municipal cash audit

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

Open **Budget → Recent cash audit**. The snapshot is computed on drawer open,
explicit refresh and successful city load, not each frame or simulation tick.
The audit distinguishes empty history, broken balance transitions and a mismatch
between the latest posted balance and live cash. Expand **Show recent postings**
to see the latest actual entries, newest first, with reasons and expected
balances for mismatches.

The TreasurySystem reads at most the latest 128 entries and one predecessor
without writing or sorting the underlying ledger. The predecessor, when
available, supplies the first comparison balance. If the supplied data begins
in the window, the opening amount is inferred from the first posting and that
first transition is explicitly unchecked. Each remaining check uses the
previous recorded balance and the actual signed amount in the treasury's
existing arithmetic. A correct latest balance does not conceal an earlier
broken transition. Credits, debits and net are amounts posted within the
window only. Rejected spending attempts never become postings.

The currency display rounds for readability but balance-chain comparisons do
not round postings. This is a cash-window diagnostic, not a full fund
accounting audit, a credit rating or a fiscal forecast. No repair, migration,
new state or save-format change is introduced.

Local verification:
- `node --experimental-strip-types --test tests/core-foundation.test.ts`
- `npm run verify:fast`
- `npm run build:typescript && python tests/smoke/gov05_recent_cash_audit_smoke.py`
