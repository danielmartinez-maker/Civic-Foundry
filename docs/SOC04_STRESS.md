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

**What helps.** The best parks nearby take away 20% of it, and an open library 10%. [Counselors](HLT05_COUNSELORS.md) take away up to 20% more, if the city pays them. Strong [traditions](LIF02_CULTURE.md) take away up to 10% more.

**Who is under stress.** Up to a level of 20%, nobody is. From 60% on, everyone is. In between, the share grows evenly.

**What it does.** People under stress go to a doctor half as often again as others, so clinics fill up faster. Households under stress have half as many children.

**Who leaves.** If more than half of the households in a building are under stress for 6 months in a row, 2% of the people under stress there leave the city each month. One better month is enough to start again. Whole households leave, so in some months nobody does and in others a family, but over time it is 2%. A town that nobody helps stops growing sooner: the sample town had 178 people after 12 years instead of 200.

**What players see.** The Housing panel has how many households are under stress, what weighs on them most, what helps, and how many people left in the last year and why. News comes if they are at least 10 and 3% of the city. The Inspector says it for a building, and the layer "Households under stress" shows it on the map.

**Who owns it.** Nobody owns stress: `City::stress` in `engine/prism/city/src/city/stress.rs` works it out from what other systems measure, with the rules in `engine/prism/city/src/stress.rs`. `Leaving` in `engine/prism/city/src/leaving.rs` owns for how long buildings are under stress and who left in the last year.

**Saves.** The optional field [`leaving`](SAVE_FORMAT.md#leaving). In an older city, all months start to count anew.

**Voluntary stress relocation.** In Housing, opt in to priority for households already in buildings with more than half their households under measured stress for six consecutive months. At the next ordinary voluntary moving round, they compete first for the existing 2% allowance, not added capacity. The same market ranking, whole-household vacancy, affordability and normal 0.1 score improvement apply. A destination must be different, retain their tenure and have observed building stress at least 10 percentage points lower; empty or unmeasured places do not qualify. The policy measures buildings, not individual diagnoses, and does not guarantee lower stress after moving. People who must move, lost their homes or just arrive keep existing precedence. If no eligible offer fits, ordinary moves proceed normally. The Housing Stress panel reports currently qualifying buildings and residents moved by priority in the latest round; the latter is a round-only observation reset on loading. The existing Residents owner performs and counts actual moves, Leaving retains the policy and duration, and no cash is transferred by the preference.

**Not there yet.** Intergenerational social mobility and broader relocation tools.
