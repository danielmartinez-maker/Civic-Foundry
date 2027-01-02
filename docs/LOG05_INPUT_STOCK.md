# How much stock will a delivery cover?

Inspect an operating business that keeps a target for its input commodity. The stock outlook compares goods it already has with its own replenishment target. It then shows two separate quantities: units on dispatched orders and units on orders still waiting for dispatch. These are goods, not truck or order counts. Cargo for another buyer or commodity is excluded.

The outcome is conditional: if all dispatched cargo arrives before any more stock is used, the target will be covered or the Inspector shows the remaining gap. A waiting order cannot cover that gap until dispatch. The countdown names the next routine order review, not the arrival of a truck. The view does not predict arrival dates, reserve a supplier or claim future production is guaranteed. Check freight routes and the buyer's latest supplier quote if goods stay short. An office or a business without a positive target has no outlook.

## Where the numbers come from

- **Stock and target:** the selected firm's inventory, for the same input commodity the economy uses when ordering supplies.
- **In transit:** dispatched active orders for that firm and commodity. The freight save validator requires one matching live truck and cargo token for each such order, including equal quantity.
- **Awaiting dispatch:** matching active orders still waiting. Cancelled and delivered orders are historical and cannot increase either total. Returned or cancelled cargo drops out of the projection; received goods are subsequently represented on the shelf.
- **Conditional gap:** the positive part of target less on-hand and dispatched units. Changes to today's production, timing and new orders remain outside this snapshot.

This is an on-demand read of the existing active order index in stable order. It does not scan order history, copy the inventory ledger, run a route search, or change a tick or save. Regional price shocks, supplier selection and freight receiving rules retain their existing owners.

## Remaining road travel

Open Input arrival forecast on a firm with an input target. The report is a snapshot of actual dispatched orders matched uniquely to their live cargo trucks. It sums those with usable bounds separately from unknown units. The minimum and maximum are remaining free-flow driving ticks on those trucks' existing routes, not delivered dates. The underlying trucks move one tick at a time and begin each edge at zero progress; the estimate subtracts only progress on the current edge. Junction holds, closed or missing edges, full downstream lanes, closed receiving windows, and trucks already past free-flow progress are unknown. Future traffic, queues, route changes, receiving delays and consumption are not forecast. Close and reopen to refresh. No pending orders are counted and no data is persisted.

## Regression record

The game records five hashes at each of 490 checkpoints across 21 played cities. Only the Inspector hash moved, in 100 checkpoints across 12 cities. The first change in fixture order is Living City at tick 180. Removing the 170 occurrences of the three new outlook lines from the captured cell text reproduces every pre-feature Inspector hash. All save, panel, overlay and picture hashes match without any filtering.
