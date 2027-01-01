# Road construction budget

Open **Budget → Road construction budget** to adopt a monthly construction limit. Enter a dollar amount with up to two decimal places and select **Apply road limit**. Leave it blank for no limit, or enter 0 to stop new roads and bridges. Older cities start with no limit.

The rule applies to road construction charged after adoption. A build with both existing and new road cells uses only its actual new work cost, including terrain and bridge costs. It is all or nothing: the city must have enough cash as well as enough of the current allowance. The Budget shows the limit, amount paid, remaining allowance and reset tick. Once a payment counts against the limit, it cannot be raised or removed until the next accounting month. Unused allowance does not carry over. Clearing a road does not refund the allowance.

The Treasury holds all of the cash. Adopting the limit does not create an account, move funds or reserve cash from any other expenditure. An accepted build uses the same Treasury posting and reason as before, so it still appears in the municipal cash statement. Resurfacing, operating bills, transit, reserves and regional programs do not use this cap.

## Implementation and verification

Prism's Treasury owns the optional budget, stored as an integer number of cents. Roads call the same Treasury debit after checking the current allowance; the same land-edit rollback restores the ledger, allowance, road cells and zoning if the survey fails. No monthly job runs to reset the allowance. The current 50-tick accounting month determines which paid amount counts. Adopting the budget is a city edit, so replay uses the same tick and typed cents.

Format 2 omits the field when the limit is off. See [Save format 2](SAVE_FORMAT.md). Run `cargo test --locked -p prism-city -p prism-game road_appropriation --lib` in `engine/prism`. The tests cover cash and capital conservation, bridge cost, no charges for refused construction or maintenance, rollover, replay, malformed saves, reload and exact input parsing.

After building, run `python tests/smoke/rust_road_appropriation_smoke.py` from the repository root. The test sets the limit via keyboard, runs an actual road tool, checks the raw ledger and refusal, reloads the live city and builds again after rollover at both viewport sizes.
