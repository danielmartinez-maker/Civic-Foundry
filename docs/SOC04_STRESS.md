# Household stress

Many small worries together weigh on a household. The game measures them for everyone who has a home.

**What weighs on people.** These add up to 100%:

| Worry                                                                                         | At most |
| --------------------------------------------------------------------------------------------- | ------- |
| Little money is left after paying for the home. Savings for 3 months halve this worry         | 30%     |
| Debts for the home                                                                            | 15%     |
| Too little work in the city. Pensioners do not mind                                           | 15%     |
| Long ways. Half for pensioners                                                                | 10%     |
| The fire brigade, police and doctors are far away, and for families with children schools too | 10%     |
| Power or water cuts                                                                           | 10%     |
| Loud streets nearby                                                                           | 10%     |

**What helps.** The best parks nearby take away 20% of it, and an open library 10%.

**Who is under stress.** Up to a level of 20%, nobody is. From 60% on, everyone is. In between, the share grows evenly.

**What it does.** People under stress go to a doctor half as often again as others, so clinics fill up faster. Households under stress have half as many children.

**What players see.** The Housing panel has how many households are under stress, what weighs on them most, and what helps. The Inspector says it for a building, and the layer "Households under stress" shows it on the map.

**Who owns it.** Nobody: `City::stress` in `engine/prism/city/src/city/stress.rs` works it out from what other systems measure. The rules are in `engine/prism/city/src/stress.rs`. Nothing is saved.

**Not there yet.** Social mobility: households do not move to another income group. People do not leave the city because of stress either. In a sample town that nobody helps, 4 of 10 households are in serious trouble after 4 years, but only one or two newcomers arrive each month. If a share of them left each month, large cities would never grow.
