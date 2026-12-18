# ECO-03: stock spoilage

Open **Economy** to see projected consumer-goods spoilage on current stock. The
quantity covers stock that would spoil at the next stock check if inventory and
firm status stayed the same. It is not cumulative waste or a sales figure. This
projection runs only when requested by the Economy drawer, never by default
simulation or animation-frame HUD snapshots.

Every 50 simulation ticks, operating and distressed retailers lose 1% of
unreserved consumer goods on hand. Wholesalers lose 0.5%. Industrial inputs,
manufactured goods, forming and closed premises, outbound reservations, and
cargo already in transit are exempt. Deliveries and production occurring
during the check are not included in that check. For example, a shop with 20
consumer-goods units and no outbound reservations loses 0.20 units. If
10 more units arrive later that tick, it has 29.80 units before any retail sale.

The physical stock sink is applied by the inventory owner. Spoilage posts no
purchase, sale, or cash transfer. Lost units can reduce later retail sales and
inventory collateral or increase normal replenishment demand. Rates are game
tuning for aggregated stock; the model does not track batch expiration dates,
cold-storage upgrades, or food waste facilities.

Save files still store the resulting on-hand quantity in the existing
inventory envelope. There is no expiry queue or time that passes offline. A
failed tick restores stock with the rest of the economy checkpoint. The frozen
legacy V7 replay does not apply the live rule.
