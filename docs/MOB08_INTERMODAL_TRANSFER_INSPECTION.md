# MOB-08: Inspect intermodal transfers

Inspect a transit stop and select **Check intermodal transfers**. The report considers arrivals at that stop and onward rides on a different mode. An interchange can be at the same stop or through one street node connected to both stops; across-street transfer time uses the two existing eight-tick stop approaches. The interface reports up to eight options and the number omitted, in deterministic order. A steep flag refers only to the modeled street approach.

The readout uses the isolated stop-journey graph and its live route-cost inputs (including blocked segments), with no separate transit graph authority. Disabled lines and platform links without actual inbound/onward ride edges do not qualify. This is a directed route-option check, not a departure prediction, reliability or available-seat guarantee, nor an assessment of station interiors. It does not create terminals, passenger transfers, fare charges, or save data; the existing mobility systems retain ownership.

Focused regression: `node --experimental-strip-types --test --test-name-pattern=MOB-08 tests/transit-routing.test.ts`. With the built game, run `python tests/smoke/mob08_intermodal_transfer_smoke.py` for the two viewport checks, state equality and disable-line fallback.
