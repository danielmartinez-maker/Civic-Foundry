# Warehouse receiving capacity

In **Economy → Freight receiving windows**, set **Warehouse receiving capacity** to **Require shelf space**. Then inspect an operating or distressed wholesale warehouse to see its limits per commodity. Unrestricted is the default and preserves prior freight behavior.

Warehouses already keep their own stocks, process goods, and sell the resulting stock. This rule uses the shelf rating on that real stock record. It does not create warehouse entities, stock, parallel balance sheets or distribution routes.

- **On hand** counts goods physically at this warehouse. **Inbound** counts only goods already on trucks going to it. **Held for returns** is space for its own outgoing goods, in case a trip is interrupted. Nothing waiting for a truck occupies shelf space.
- Before a new warehouse-bound truck can leave, the entire order must fit. The order remains waiting if it does not. Time, supplier selection, road access, freight charges and any receiving window still apply. Existing trips finish normally; the city does not throw away stock or turn a truck around when the policy changes.
- Starting an outbound trip leaves its space held for a possible return. On arrival elsewhere the hold ends; on cancellation the returned goods replace the hold with stock. Warehouses also leave both holds open when processing goods. No stock is taken twice or bought through a second settlement.
- New warehouse restock orders do not aim above the configured shelf rating. An older waiting order larger than a shelf can never fit while the rule is on. Use **Unrestricted** to release that policy constraint if needed. The Inspector reports orders too large for the current space; that does not mean space is their only possible obstacle.

## Implementation and save

The Economy owns the rule. A saved enum in `economyDomain.freightVehicles.warehouseAdmission` contains `shelfSpace` only when enabled; omitted means `unrestricted`. Format 2 is unchanged and unknown values are rejected. A typed city edit can be recorded and replayed. Holds are derived from active shipments in vehicle order, and the per-round calculation is discarded. A closed warehouse and its cargo still follow the existing closure/cancellation rules. No change to import/export accounting, truck routing or the freight receiving schedule.

## Verification

In `engine/prism`, run `cargo test -p prism-city warehouse_admission`. With a current build, run `python tests/smoke/rust_warehouse_admission_smoke.py` from the repository root. The browser opens the Living City, sets both independent freight options, reloads its save, opens a real warehouse, and checks that the Inspector does not mutate the city.

## Municipal input shelf expansion

Select an operating wholesale warehouse, then choose **Expand input shelf for $500** in the Inspector. A municipal contract adds one quarter of that firm's nominal storage rating to its actual prepared input shelf, up to twice the nominal rating for new purchases. The displayed quote identifies the current firm and exact capacity. Replaced firms, changed quotes, unavailable shelves, and insufficient Treasury funds cannot be charged. Older larger capacities are preserved.

The existing per-commodity stock record stores the new capacity. Goods on hand, target stock, incoming and return holds, waiting orders, and existing cargo remain untouched by the purchase. The city uses its existing Treasury and journal, and the original receiving policy remains unchanged. Where shelf-space admission is enabled, the normal dispatcher can admit orders that actually fit the enlarged shelf; capacity does not promise a supplier or delivery.
