# Water charges

The city can charge for water. The panel **Budget → Water charges** has one price for all homes, from free to $1.00 for each unit, and firms pay the same unless a player changes it. New cities and older saves start with free water, and go on exactly as before until a player sets a price.

**What is charged.** Water flows every ten ticks, five times a month. Each time, the [water meter](UTL04_POTABLE_PROPERTY_METER.md) of a building shows what really arrived, and those who use it pay for that at once. Water that did not arrive costs nothing. No sums of water are kept: a bill is always the reading of that moment times the price.

**Who pays.** Each person who lives in a building and each job that is filled there pays the same share, as if the building were full. Nobody pays for the share of empty homes and jobs, so the city earns less from half-empty buildings. If more people live there than it has room for, they share all the water.

**What firms pay.** Players choose whether firms pay half the price of homes, the same or twice as much. The panel says what homes and firms pay each month, and what firms would pay with the other choices. If firms pay more, homes can pay less for the same income of the city. But firms with little profit can go bankrupt.

**Base fee.** Plants and pipes cost money even if nobody opens a tap. Players can also ask each home and firm with running water for a base fee of $2, $5 or $10 a month, whatever it uses, with or without a price for each unit. They pay a fifth of it at each reading. Homes without water in a reading pay nothing for it. Firms pay half or twice as much if they do for water, and [low incomes](UTL09_SOCIAL_TARIFF.md) get the same help. The fee brings in steady money also if people use little water. But it weighs more on small homes, and nobody likes it: the city becomes less attractive by up to 5%. A [board of experts](INS01_UTILITY_BOARD.md) covers the costs with prices alone, so the fee ends when it starts, and there is none as long as it stays.

**Low incomes.** Households with low incomes can pay half or nothing. See [Help with water bills](UTL09_SOCIAL_TARIFF.md).

**From what money.** Everyone pays in whole cents from their own accounts:

| Who        | Pays from | If that is not enough                           |
| ---------- | --------- | ----------------------------------------------- |
| Households | Savings   | They borrow, as for any other cost              |
| Firms      | Cash      | They borrow from lenders, as for any other cost |

So the city always gets the whole bill, and unpaid bills turn into private debt instead of arrears. Water counts as a cost in the margin and profit of a firm. Firms that owe more than their limit go bankrupt, which happens more often if water is dear.

**What the city gets.** The money waits until the next settlement, which posts it as "Water charges". It counts as recurring income: for the monthly balance, the rating and the limit for bonds.

**What is a good price.** A water plant costs $170 each month and delivers 750 units if it runs full, so it breaks even at about $0.25. People accept that. Above it, the city becomes less attractive to newcomers, by up to 15% at $1.00. In the living starter town, 5,000 ticks at one price gave:

| Price | Income each month | Bankrupt firms |
| ----- | ----------------- | -------------- |
| Free  | $0                | 72             |
| $0.05 | $33               | 73             |
| $0.25 | $164              | 85             |
| $0.50 | $327              | 101            |
| $1.00 | $655              | 106            |

**What players can read.** The panel compares the income to what water plants cost. The Inspector shows the monthly bill of a building and how much of its water is paid for, and what a firm paid in its last cycle.

**Who owns it.** `WaterCharges` in `engine/prism/city/src/water_charges.rs` owns the price, the base fee and the money that the treasury has not got yet. `city/src/city/water_charges.rs` reads the meters and asks `Households` and the `Ledger` of firms to pay. Cash of the city only moves through `Treasury`.

**Saves.** Optional fields, without a new format. See [the save format](SAVE_FORMAT.md#water-charges).

**Not there yet.** Different prices by district, and cutting off those who do not pay. Charges for sewage are in [Sewage charges](UTL09_SEWAGE_CHARGES.md).
