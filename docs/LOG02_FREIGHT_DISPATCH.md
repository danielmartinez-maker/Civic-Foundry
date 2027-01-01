# Freight dispatch priorities

Open **Economy → Freight dispatch**. The default sends supply requests before exports, as the city always did. **Oldest requests first** gives the longest-waiting order precedence, even when it is an export. **Largest requests first (units)** gives larger orders precedence so scarce truck slots can carry larger existing requests. It can leave small requests waiting. A tie uses the original priority then the stable order number. Changing priority never cancels or redirects freight already in transit.

The live report shows occupied versus total fleet slots, the genuine waiting supply/export counts and their oldest wait in ticks. Waiting counts exclude dispatched requests even if the truck is held at a bay. Routes, source availability, gateway limits, warehouse shelf limits and receiving windows still govern dispatch and delivery; an unreachable request cannot take a slot. The policy does not add carriers, truck capacity, artificial demand, stock, charges or multi-order shipments.

The Economy owns the choice through its existing typed city edit. Optional format-2 `economyDomain.freightVehicles.dispatchOrdering` stores `oldestFirst` or `largestFirst`; absent means `supplyFirst`. Unknown choices cannot load. Existing orders and truck/stock/sector accounting remain authoritative. Only upstream sorting changes, not the route calculation or supplier selection. A real multi-order shipment model remains future work.

Run `cargo test -p prism-city freight_dispatch_ordering` from `engine/prism` and `python tests/smoke/rust_freight_dispatch_smoke.py` against the current packaged browser distribution. The regression uses one scarce fleet slot, actual orders of different sizes and ages, an unreachable request, and actual return/retry accounting.
