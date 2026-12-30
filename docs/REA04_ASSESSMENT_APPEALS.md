# Property assessment appeals

Inspect an occupied private building. If its surveyed condition is 80% or below, the Inspector offers a review. It shows the ordinary base, corrected base, estimated tax relief at current district and city rates, and the tick of the next bill. Approving the correction changes the Budget tax-base projection immediately. Cash moves only when the city actually collects taxes.

The assessor discounts a whole percentage equal to half the loss of condition, rounded down. Condition 80 qualifies for 10%; condition 40 qualifies for 30%; condition zero qualifies for 50%. Private homes, shops and industry use the same rule. Construction, city-owned homes and buildings with no matching survey have no eligible bill. A public petition for a lower tax **rate** remains a different decision.

One correction applies per building per bill. A rate change after approval changes estimated dollars but not the approved percentage. Settlement applies the reduced base at the final rate and clears the correction; a new review is possible for a later bill. Demolishing or replacing a building cancels its correction even if a new structure reuses the same cell.

## Saving

The current save format is unchanged. Only pending corrections are written to the existing lot-building record. A missing field means no correction, including in older saves. Discounts outside 10–50% and corrections attached to construction or publicly owned homes are refused during loading. A repair after the decision does not invalidate its already approved percentage.

## Checking the rule

From `engine/prism`, run `cargo test -p prism-city --lib assessment::tests`. After a production build, run `python tests/smoke/rust_assessment_appeal_smoke.py` from the repository root to approve an individual appeal, reload it, and collect the bill from the actual Inspector at desktop and compact widths.
