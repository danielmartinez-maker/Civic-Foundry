# Protests

Residents who have been against the mayor for long do not wait for the next [election](POL02_ELECTIONS.md). They march and close a street.

**When people march.** At the end of a month, fewer than 35% of the adults in a [service district](POL01_PUBLIC_OPINION.md) approve of the city, for the third month in a row. If the mayor just broke a promise from a [petition](POL04_PETITIONS.md) there, people march at once, unless at least half approve. Districts with fewer than 50 adults do not march. There is one march at a time, where most adults are against the mayor, and a district waits at least 400 ticks from one march to the next. There is no chance in it.

**What happens.** A fifth of those against the mayor march for what they miss most. They close the street of the district with the most cars and trucks for 100 ticks, which is two months. Everyone else has to drive around it. If the district has no open street of its own, they march without closing one.

**What the mayor can do.**

| Answer                        | The street           | Votes in the district |
| ----------------------------- | -------------------- | --------------------: |
| Talk, and things get better   | is open at once      |         4 points more |
| Wait                          | is closed to the end |        3 points fewer |
| Send the police               | is open at once      |        6 points fewer |
| Talk, and nothing gets better | is open at once      |        8 points fewer |

After talks, 5 more in 100 have to approve of the city than when the march began, at the end of any month within the next 400 ticks. It does not matter how that happened. The police can only come if the city has a police station. Votes change until the next election is over, by at most 15 points for all marches of a term. Like petitions, marches change votes and not minds: the approval stays the same.

**What players see.** The City panel says who marches for what, what helps, and how the city would vote after each answer. Before that, it says which district is angry and for how long. A message comes when a march begins, people walk on the closed street on the map, the Inspector names it, and the newspapers write about it.

**An example.** In the sample town, where nobody does anything for years, the first march comes after three years. 15 residents march for homes that they can pay.

**Who owns it.** `Protests` in `engine/prism/city/src/protests.rs` owns how long districts have been angry, the march, what was said in talks and what people remember. `Obstructions` owns the closed street. `city/src/city/protests.rs` connects them with opinion, petitions and traffic.

**Saves.** One optional field, `protests`, without a new format. See [the save format](SAVE_FORMAT.md#protests).

**Not there yet.** Riots, strikes, people who are hurt, votes that residents start, and votes about single buildings or streets.
