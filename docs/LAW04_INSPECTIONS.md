# Inspections of buildings

Buildings wear out, and most owners repair them only when that pays. A city can hire inspectors who look at private buildings and make owners repair those that are run down.

In the City panel, under Inspections, players choose how many inspectors there are and how strict the rules are.

| Inspectors | See each building | Cost            |
| ---------- | ----------------- | --------------- |
| None       | never             | nothing         |
| Few        | once in two years | $60 for a visit |
| Many       | twice a year      | $60 for a visit |

| Rules   | Condition that a building needs |
| ------- | ------------------------------: |
| Lenient |                             60% |
| Usual   |                             70% |
| Strict  |                             80% |

**What inspectors do.** Each month they see the next buildings on their list, one after the other. If the condition of one is too bad, its owner gets an order to repair it within 100 ticks, or two months. They wait in months after the city did not pay all its bills. Homes that the city owns are its own business, and buildings under renovation are left alone.

**What owners do.** When the time is over:

- Owners whose tenants pay for half of the building or more repair it. Then no part of it is worse than 10 points above what the rules ask for.
- All others have no money for that. They pay a fine of 50 cents for each square meter that tenants pay for, and get another two months. Empty buildings bring no fines, as their owners earn nothing.
- If players want it, the city pays for these repairs instead, and nobody pays a fine. That costs $1 for each square meter of floor and each point of the condition that comes back, as [rebuilding](RSK04_RECONSTRUCTION.md) does, and comes with the bill of the inspectors. A city that did not pay all its bills of last month helps nobody.
- If a building is good enough by then, as its owner renovated it or the rules changed, the order ends.

**What it is good for.** Buildings in good condition are worth more. They lose less in [earthquakes](RSK01_EARTHQUAKES.md), and fewer people in them are hurt.

**What it costs.** The city pays the inspectors each month. Fines bring some of that back. Repairs do not change what tenants pay.

**What players see.** The City panel says how many buildings are below the rules, what inspectors cost, how many owners have an order, how many buildings were repaired and what the fines brought. The map layer "Condition of buildings" shows the condition of each, with an exclamation mark where the owner has an order. The Inspector says until when and how high the fine can be.

**An example.** Without inspectors, the buildings of the sample town are at about 85% on average after five years, and between 60% and 70% after ten. Then renovations by owners hold them there.

**Who owns it.** `Inspections` in `engine/prism/city/src/inspections.rs` owns the plan, the orders and the fines that the treasury has not got yet. `city/src/city/inspections.rs` runs it at the end of each month, after buildings aged. `Lifecycle` stays the only owner of the condition of a building. See [the save format](SAVE_FORMAT.md#inspections).

**Not there yet.** Rules about anything but the condition, higher rents after repairs, closing dangerous buildings, and taking owners to court.
