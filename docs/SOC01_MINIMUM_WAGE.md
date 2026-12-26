# Minimum wages

Players can make firms pay people with low incomes more. The choice is in the Housing panel, under Minimum wage: 10%, 20% or 30% more than firms pay by themselves. It is free for the city and can change at any time.

**What people get.** With full work, someone with a low income earns $1,500 a month without the rule, and $1,650, $1,800 or $1,950 with it. Middle and high incomes stay as they are. Help for people without work and pensions do not rise either, so the rule only reaches those who work.

- Fewer households are [poor](SOC01_POVERTY.md).
- More homes are within their means. They look at all homes again as soon as the rule changes.
- They save more, or pay their debts and [late rent](REA02_EVICTIONS.md) back.
- They need less [rent assistance](SOC05_RENT_ASSISTANCE.md), so that costs the city less.

**What firms pay.** Only simple jobs get more expensive. A firm with half of its jobs of that kind pays 15% more wages for a rule of 30%. Firms do not raise their prices. Weak ones earn less, borrow and close sooner, and those who worked there need other work.

**What players see.** For each other choice, the panel says how many households would be poor, how much more firms would pay, and how many firms would start to lose money. It works that out from the people, prices and last books of today, as if nobody moved and no firm closed.

**Who owns it.** `City` keeps the choice, and `Incomes` in `engine/prism/city/src/homes.rs` turns it into what people earn and what a job costs. The home market, households, poverty and rent assistance all ask it. Firms get it with everything else they need in a tick. See [the save format](SAVE_FORMAT.md#minimum-wage).

**Not there yet.** Incomes that differ within an income group, wages by trade, and unions that bargain with firms.
