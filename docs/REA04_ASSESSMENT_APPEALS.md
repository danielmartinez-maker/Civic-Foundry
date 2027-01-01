# Property assessment appeals

Inspect an occupied private building. If its surveyed condition is 80% or below, the Inspector offers a review. It shows the ordinary base, corrected base, estimated tax relief at current district and city rates, and the tick of the next bill. Approving the correction changes the Budget tax-base projection immediately. Cash moves only when the city actually collects taxes.

The assessor discounts a whole percentage equal to half the loss of condition, rounded down. Condition 80 qualifies for 10%; condition 40 qualifies for 30%; condition zero qualifies for 50%. Private homes, shops and industry use the same rule. Construction, city-owned homes and buildings with no matching survey have no eligible bill. A public petition for a lower tax **rate** remains a different decision.

One correction applies per building per bill. **Severe surveyed damage:** condition at most 50% (at least a 25% reduction under the existing formula) qualifies for a freely chosen fixed 2- or 3-bill term. The ordinary one-bill action remains available. The extended action rechecks the stable building identity, approved percentage and next billing tick; stale terms are refused without an edit. A term cannot be stacked or renewed while active. A rate change after approval changes estimated dollars but not the approved percentage. The ordinary monthly budget collects the real property bill at the applicable rate and consumes exactly one remaining bill, after which the Inspector shows the new count. Once the last bill is collected, the ordinary assessment returns. Demolishing or replacing a building cancels its correction even if a new structure reuses the same cell.

## Saving

The current save format is unchanged. Only pending corrections are written to the existing lot-building record. Missing `assessmentDiscount` means no correction; absent `assessmentBillsRemaining` with a discount represents the original one-bill contract. The optional remaining count is written only for 2/3 pending bills and requires a valid 25–50% percentage. A count without a percentage, explicit 0/1/out-of-range count, impossible calendar, discount outside 10–50%, or correction attached to construction/public housing is refused. A repair after the decision does not invalidate its already approved percentage. No new ledger, bill or format is introduced.

## Checking the rule

From `engine/prism`, run `cargo test -p prism-city --lib assessment::tests`. After a production build, run `python tests/smoke/rust_assessment_appeal_smoke.py` from the repository root to approve an individual appeal, reload it, and collect the bill from the actual Inspector at desktop and compact widths.

For the extended term run `python tests/smoke/rust_assessment_multi_bill_smoke.py` against the actual packaged runtime. It checks the three actual bill boundaries, live countdown, expired state, keyboard focus, exact reload, and no treasury change on approval.
