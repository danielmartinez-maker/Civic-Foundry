# Rent arrears and evictions

Households pay for their home, water and other things from their income. If that is not enough, they use their savings, and then they borrow. Renters who owe something are behind with their rent.

In the Housing panel, players choose when owners can evict them.

- **Never.** This is how every city starts. Owners wait, but they do less for their buildings: of the upkeep that households pay who owe three months of rent or more, half is missing. So buildings with many of them wear a little faster.
- **After 6 months of rent,** or **after 3.** Owners can go to court about households that owe so much.

**Due process.** A new or stricter rule begins 50 ticks after it was chosen, so that all get a notice. After that, courts decide a tenth of all cases each month. A milder rule holds at once.

**Those who lose their home** look for another from the next month on, before others. Owners ask who did not pay before. They only let them rent what costs less than 70% of the income of a household with a low income (64% and 56% for the others), and not in the same building. [Rent assistance](SOC05_RENT_ASSISTANCE.md) counts for that. So those who lost their home need cheap homes, help, or a [home of the city](SOC05_PUBLIC_HOMES.md). Until then they can sleep in a [shelter](SOC02_SHELTERS.md). Of those without a bed, a quarter leaves the city each month. Debts move with a household to its next home, and are gone if it leaves the city.

**What it does to a city.** In a sample town of 188 people without cheap homes, 25 of 40 households that rent were behind after two years. With evictions after 3 months of rent, the town shrank to 156 people in the third year and grew again after that, with new people who could pay. After six years, 7 of 24 were behind instead of 39 of 45. Without evictions, the buildings were 3 points worse after six years than if unpaid rent did not matter.

**What players see.** The Housing panel says how many households that rent are behind, what they owe, how many could be evicted, and how many people lost their home last month. The Inspector says it of each building. The city never evicts anyone from its own homes, and these are not counted.

**Who owns it.** `Evictions` in `engine/prism/city/src/evictions.rs` owns the rule and its notice. `Households` owns the money, also of those who lost their home, and `Residents` who lives where and who looks for a home. See [the save format](SAVE_FORMAT.md#evictions).

**Not there yet.** Commercial leases, evictions of owners who do not pay their bank, plans to pay debts back, and courts as buildings. Those who move by choice still leave their debts behind, as before.
