# Freight dispatch priorities

Open **Economy → Freight dispatch**. The default sends supply requests before exports, as the city always did. **Oldest requests first** gives the longest-waiting order precedence, even when it is an export. **Largest requests first (units)** gives larger orders precedence so scarce truck slots can carry larger existing requests. It can leave small requests waiting. A tie uses the original priority then the existing lexicographic order ID (for example, order:12 precedes order:6). Changing priority never cancels or redirects freight already in transit.

The live report shows occupied versus total fleet slots, the genuine waiting supply/export counts and their oldest wait in ticks. Waiting counts exclude dispatched requests even if the truck is held at a bay. Routes, source availability, gateway limits, warehouse shelf limits and receiving windows still govern dispatch and delivery; an unreachable request cannot take a slot. The policy does not add carriers, truck capacity, artificial demand, stock, charges or multi-order shipments.

The Economy owns the choice through its existing typed city edit. Optional format-2 `economyDomain.freightVehicles.dispatchOrdering` stores `oldestFirst` or `largestFirst`; absent means `supplyFirst`. Unknown choices cannot load. Existing orders and truck/stock/sector accounting remain authoritative. Only upstream sorting changes, not the route calculation or supplier selection. A real multi-order shipment model remains future work.

Run `cargo test -p prism-city freight_dispatch_ordering` from `engine/prism` and `python tests/smoke/rust_freight_dispatch_smoke.py` against the current packaged browser distribution. The regressions use one scarce fleet slot and seventeen slots across multiple route batches, actual orders of different sizes and ages, lexicographic ties, unreachable or unfulfillable requests, and actual return/retry accounting and sector balance.


## Municipal freight capacity contract

In Economy > Freight dispatch, the city may pay $2,500 once for five more concurrent dispatch slots, provided the resulting capacity is no greater than 200. The contract buys capacity in the existing shared carrier model, not specific physical trucks. Existing cargo and truck identifiers do not change upon purchase. The next ordinary dispatch rounds can allocate additional real orders, subject to supplier stock, routes and delivery conditions. The same Treasury and carrier capacity owners record the purchase. A stale quote, insufficient funds, or a cap over the limit are refused without mutation. Old saves with more than 200 slots remain intact but cannot purchase more. No new save field or alternative cargo ledger is used.
