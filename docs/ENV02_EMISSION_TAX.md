# A tax on emissions

Factories make [the air](ENV02_AIR.md) dirty. The city can take money from them for it, at a low, medium or high rate, in the City panel under Air.

**What factories pay.** They pay for each worker in each cycle of work, as each worker makes a certain amount of dirt. Filters take away 60% of the dirt, and so 60% of the tax.

| Rate   | For a worker without filters | With filters |
| ------ | ---------------------------- | ------------ |
| Low    | $0.04                        | $0.016       |
| Medium | $0.08                        | $0.032       |
| High   | $0.12                        | $0.048       |

A worker earns $0.35 or more in a cycle, and filters cost $0.04 for each.

**Who buys filters.** Owners do if they save enough by it. At the low rate filters cost more than they save, so all factories pay and the air stays as it is. At the medium rate only factories with more than 20 jobs save enough. At the high rate all do. Nobody has to be told, but the city can still make all factories use filters.

**What it does to them.** They earn less, so weak ones get into trouble sooner. [Subsidies](ECO04_SUBSIDIES.md) are a way to help them.

**When the city gets it.** Firms settle their books every 250 ticks, or five months. The treasury has the money at the end of the same month, as "Tax on emissions".

**What players see.** The City panel says how many factories use filters and what all of them pay, or without a tax what a medium rate would do. The Inspector says it for a factory.

**Who owns it.** `EmissionTax` in `engine/prism/city/src/emission_tax.rs` owns the rate and what the treasury has not got yet. `EmissionRules` there decides who uses filters; nothing stores that. `Ledger` moves the money. See [the save format](SAVE_FORMAT.md#emission-tax).

**Not there yet.** A tax on vehicles or power stations, trade of rights to emit, and founders who stay away because of the tax.
