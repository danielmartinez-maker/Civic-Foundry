# CIV-04: Ambulance queue aging

Live ambulance dispatch uses the medical call's existing severity and how long it has waited. Its priority increases by one third of the game scale per 100 simulation ticks, up to the maximum score of 100. At equal priority the older call is attempted first; same-tick ties keep the existing job-ID order. Fresh calls still rank mainly by severity. This prevents a continuing supply of newer maximum-severity calls from always jumping a long-waiting call that has reached the cap.

Dispatch still needs a free unit and a valid road route in both directions. A highly ranked but unreachable call keeps waiting without blocking reachable calls. Calls already assigned are not preempted, and nonmedical priorities and the legacy no-triage job order are unchanged.

Inspect a clinic or hospital to see the highest-ranked waiting call across the city. The displayed number is a game queue score, not a clinical measure or a guarantee that this facility will answer. The separate intake row still describes patients waiting for beds, not ambulance calls.

The dispatcher recomputes scores from existing call creation ticks, severity and the unchanged ten-tick service cadence. A save/reload does not reset queue age. No save fields, route changes, new randomness or persistent triage ledger were added. Recycling markets are outside this slice.
