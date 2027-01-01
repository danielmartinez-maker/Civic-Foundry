# Cleaning dirty ground

Sewage that no sewer takes makes ground and water dirty. Dirty ground harms those who live on it, and water plants make less there. Rain and time clean it slowly: 4% a month, and 40% in running water. The city can pay crews that dig the dirt out. The choice is in the City panel.

| What                       | Number                                                                  |
| -------------------------- | ----------------------------------------------------------------------- |
| What crews take each month | 25% of the dirt, everywhere                                             |
| Price                      | $1,200 for each spot that is as dirty as it can be, and less for others |
| Clean ground               | Costs nothing                                                           |

Crews help after the sewers are built. As long as sewage still flows out, it makes the same ground dirty again, and the city pays again each month.

**What players see.** The City panel says how many spots are dirty, what crews take and what that costs now. The map of dirty ground and the Inspector show each spot.

**Who owns it.** `GroundCleaning` in `engine/prism/city/src/city/ground_cleaning.rs` has the choice and what was cleaned. `Soil` still owns how dirty each spot is.

**Saves.** The optional field [`groundCleaning`](SAVE_FORMAT.md#ground-cleaning). Older cities pay nobody.

**Not there yet.** Closed mines and quarries, old landfills and factories, and single spots that crews clean first. The numbers are first guesses.
