# Goals

The City panel has ten goals. They give players something to aim for. By themselves they change nothing: players choose a reward for those that take a year, and can have their tools come with the size of the city. See [Policy areas, and tools step by step](GAM02_POLICY_AREAS.md).

**Size.** The city reaches these at the end of the month in which it has that many residents: Village (250), Town (1,000), City (5,000) and Metropolis (20,000). The panel shows the next one.

**A good year.** For these, the city must be good enough at the end of twelve months in a row. One month that is not good enough starts the count anew.

| Goal              | What it takes                                                                  |
| ----------------- | ------------------------------------------------------------------------------ |
| Balanced budget   | The month brings in at least what it costs, without loans                      |
| Work for everyone | 92% of the workforce has work                                                  |
| Good services     | Service quality of homes of 70%                                                |
| Healthy city      | Healthcare access of residents of 70% on average                               |
| Green city        | Parks nearby for 60% of residents, counted by what the parks are worth to them |
| Popular mayor     | 60% of adults approve                                                          |

Months only count from 250 residents on, as a few homes around one clinic would do too easily what is hard for a city.

**What players see.** For each goal the panel shows how far the city is, how it does now and what helps. A message tells when a goal is reached. Below are all goals that are reached, with their ticks. They stay reached if the city does worse later.

**Who owns it.** `Goals` in `engine/prism/city/src/goals.rs`. The review at the end of the month only reads the city: with or without goals, it develops in the same way. See [the save format](SAVE_FORMAT.md) for the one optional field.

**Not there yet.** The numbers are the same on each map, and players cannot set goals of their own. The ten ordinary goals are the same at all levels of difficulty. The optional [Market Street, 1954](MOD02_MARKET_STREET.md) start has a separate bus restoration charter.
