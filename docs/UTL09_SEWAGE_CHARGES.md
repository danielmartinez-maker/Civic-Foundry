# Sewage charges

The city can charge for sewage. The panel **Budget → Sewage charges** has one price for the whole city, from free to $1.00 for each unit. New cities and older saves start with free sewage, and go on exactly as before until a player sets a price.

**What is charged.** Water flows every ten ticks, five times a month, and plants collect what comes back. Each time, those who use a building pay for the sewage that plants collected from it, at once. Sewage that plants did not collect costs nothing. No sums of sewage are kept: a bill is always the collected reading of that moment times the price.

**Who pays.** Each person who lives in a building and each job that is filled there pays the same share, as if the building were full. Nobody pays for the share of empty homes and jobs, so the city earns less from half-empty buildings. If more people live there than it has room for, they share all the collected sewage.

**What firms pay.** Players choose whether firms pay half the price of homes, the same or twice as much. The panel says what homes and firms pay each month, and what firms would pay with the other choices. If firms pay more, homes can pay less for the same income of the city. But firms with little profit can go bankrupt. It is a separate choice from that for water.

**Low incomes.** Households with low incomes can pay half or nothing. See [Help with water bills](UTL09_SOCIAL_TARIFF.md).

**From what money.** Everyone pays in whole cents from their own accounts:

| Who        | Pays from | If that is not enough                           |
| ---------- | --------- | ----------------------------------------------- |
| Households | Savings   | They borrow, as for any other cost              |
| Firms      | Cash      | They borrow from lenders, as for any other cost |

So the city always gets the whole bill, and unpaid bills turn into private debt instead of arrears. Sewage counts as a cost in the margin and profit of a firm. Firms that owe more than their limit go bankrupt, which happens more often if sewage is dear.

**What the city gets.** The money waits until the next settlement, which posts it as "Sewage charges". It counts as recurring income: for the monthly balance, the rating and the limit for bonds.

**What players can read.** The panel compares the income to what water plants cost. The Inspector shows the monthly bill of a building and how much of its collected sewage is paid for, and what a firm paid in its last cycle.

**Who owns it.** `SewageCharges` in `engine/prism/city/src/sewage_charges.rs` owns the price and the money that the treasury has not got yet. `city/src/city/sewage_charges.rs` reads the last sewage pass and asks `Households` and the `Ledger` of firms to pay. Cash of the city only moves through `Treasury`. The sewage pass stays the only record of what plants collected.

**Saves.** Optional fields, without a new format. See [the save format](SAVE_FORMAT.md).

**Not there yet.** Different prices by district, and cutting off those who do not pay. There is a [base fee](UTL09_WATER_CHARGES.md) for water, and none for sewage. Water charges stay as they are; see [Water charges](UTL09_WATER_CHARGES.md).
