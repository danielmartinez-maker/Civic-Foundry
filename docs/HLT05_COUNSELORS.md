# Counselors

People under [stress](SOC04_STRESS.md) can talk to somebody who knows how to help. The city can pay counselors in its clinics and hospitals.

**What they do.** Counselors take away up to 20% of what weighs on a household. How much depends on how well doctors reach the building, so they do nothing where no clinic is near or where it has no time. They add to what parks and libraries do.

**What follows.** Fewer households are under stress. So fewer people get a [long-term illness](HLT02_LONG_ILLNESS.md), clinics have fewer visits, more households have children, and fewer people leave the city.

**What it costs.** $0.40 a month for each resident whom clinics reach. The bill comes with the next monthly settlement, as part of the costs of services.

**What players see.** The City panel has the choice. Before it, players read how many residents counselors would reach, what share of the households would still be under stress and what it would cost. After it, they read what it would be without them.

**Who owns it.** `Counselors` in `engine/prism/city/src/counselors.rs` owns the choice and the unpaid bill. Stress still has no owner; `City::stress_with` works it out with or without them.

**Saves.** The optional field [`counselors`](SAVE_FORMAT.md#counselors). Older cities have none.

**Not there yet.** Single diagnoses, medicines, health insurance and own buildings for counselors. The share that they take away and the price are first guesses.
