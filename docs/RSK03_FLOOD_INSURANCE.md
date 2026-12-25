# Flood insurance

In the City panel, under Floods, players can insure the buildings of the city against [floods](RSK01_FLOODS.md), for half of the damage or for all of it. A city starts without.

**What it costs.** Each month, the city pays for every building that the worst flood can reach: $20 for 1,000 square meters of floor under a meter of water or more, less where the water is lower, and half of that for half of the cover. Four small homes beside a river cost $16 a month. The premium follows the city as it is now. So it rises with each building near the water, and falls when players put up barriers or raise the ground. It is a part of the costs of services.

**When it begins.** More cover counts 150 ticks after players choose it. People know of a flood 60 ticks before it comes, and none lasts longer than 80, so nobody can buy cover for a flood that is sure to come. Until then it costs nothing, and what was covered before stays covered. Less cover counts at once.

**What it does.** While a building stands in water, insurers note what its structure, its systems and its exterior lose. Once the flood is over, they give back their share, up to one point of each in every 10 ticks. The worst flood takes up to four months to repair. A building is never better than new. Work waits while a building is renovated, and ends if it is demolished. Building sites are not insured.

**If the city cannot pay.** When a city does not pay all its bills of a month, the insurance ends. Damage from before is still repaired. Players can choose cover again, and wait again.

**What players see.** The City panel says what is covered, for how much and from when, whether the insurance ended, and how many buildings wait for repairs. The Inspector says so of each building.

**Who owns it.** `FloodInsurance` in `engine/prism/city/src/flood_insurance.rs` owns the cover and what is still to repair, by building. `Lifecycle` keeps the condition of buildings, and `Flood` says where the water is. See [the save format](SAVE_FORMAT.md).

**Not there yet.** Resilience standards for new buildings, insurance that owners buy, cover for power stations, water plants, roads and parks, storms, and money instead of repairs.
