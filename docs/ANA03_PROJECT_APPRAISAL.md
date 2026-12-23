# ANA-03 / 25959: development project appraisal

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

Select a building with an active financed project. Its Inspector uses the
existing development finance pro forma and its scheduled completion tick. The break-even exit value
is the pro forma total cost, including costs and carry already in the book.
Surplus or shortfall is stabilized asset value less total cost, undiscounted.

The presentation shows separate 10% stabilized-value downside and 10% hard-cost
overrun, then both together. It rounds each adverse change to the nearest cent
with half cents rounding up. Base dollar amounts use the project's existing
dollar-to-cent convention. Other costs, including lender carry, permitting fees
and the schedule, remain fixed. The cases are comparative exposures, not new
financing decisions, IRR estimates, or predictions. Invalid or unsafe monetary
amounts do not produce comparisons. No project means no appraisal section.

The development finance book remains the sole owner. Inspection does not
write a command, modify a project, post to a ledger, or alter the save format.

Verify with:
- `node --experimental-strip-types --test tests/development-policy-presentation.test.ts`
- `npm run verify:fast`

The focused suite covers exact cent rounding, break-even, invalid and overflow
values, a seeded financed project, and state equality before and after inspection.
