# ECO-06 — Domestic freight price lock (42889)

Open Economy → Freight dispatch → Domestic freight pricing. The default uses the actual local commodity index when a firm-to-firm delivery completes. Opting into dispatch pricing locks the existing local index at actual departure, not while the order waits, not at the initial supplier search, and not at the last receiving bay.

The mode changes only future departures. An already locked load continues to settle under its locked terms even if the mode is switched off; a previously dispatched live-price load is not retroactively locked. Cancellation returns goods through the ordinary Economy path without settling; a retry samples the current index and policy. Regional imports/exports, route pricing and handling surcharges are unchanged.

The existing Markets owner holds the opt-in flag and supplies the existing bounded index. A local Shipment stores at most one optional index [0.7, 1.4]. The same end_shipments ledger computes quantity × commodity basis × index once for both buyer input cost and seller revenue. The game does not freeze commodity scarcity, wages, retail prices, supplier selection, cargo quantity or storage. There is no new price history, cash or stock owner.

Default-omitted optional format-2 fields are described in SAVE_FORMAT. Existing saves lack the fields and retain live pricing. The bounded snapshot may only occur on firm-to-firm freight; load rejects invalid indices. No save-format or game-version bump.

Remaining scope: input substitution, inflation, broader merchant price contracts and regional pricing policy.
