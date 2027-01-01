# Written firm appeal continuances

The Economy panel's **Petitions of firms** section offers one written continuance when the mayor has a real unanswered appeal. It costs $250 from the existing Treasury, and shifts the original due date by 50 ticks (one accounting month). It neither promises nor refuses the requested tax or service change. For example, an appeal filed at tick 250 and normally due at 350 can be continued once to tick 400. If the mayor ignores it until 400, the existing appeal outcome is `ignored` and firms remember that failure.

The option is refused for an absent, answered, promised or expired appeal, an already continued appeal, an unverifiable filing date, or insufficient cash. A refusal does not change either the deadline or the ledger. A promise made after the continuance uses the ordinary promise time, with no extra extension. No fee is charged unless the player chooses the action successfully.

The option reads the actual open appeal and existing city cash. `Appeals` owns the response deadline; the typed City edit first checks a pure quote, then pays one posting `Firm appeal continuance` through the Treasury and changes the open appeal. The cash statement classifies the administrative fee as an operating debit. The expiry scheduler and existing trust/legitimacy consequences stay unchanged.

`appeals.open.continued` is an optional format-2 boolean. Absent or false means the original deadline and omitted on save. True is valid only for an unanswered appeal whose due date is 150 ticks after a positive filing tick on the existing 250-tick appeal cycle, with filing at or before the current tick and expiry still in the future. Promise, expiry and resolution remove the marker; no save version bump.

## Verification

Run `cargo test --locked -p prism-city continuance --lib` in `engine/prism`, which covers the response boundary, one-time rule, actual debit, poor-city refusal, answered refusal, save/reload, malformed dates, replay, and extended expiry. With a built game, `python tests/smoke/rust_appeal_continuance_smoke.py` tests the actual charge, named undo/redo, loaded duplicate refusal and expiry at tick 400 at desktop and compact sizes.
