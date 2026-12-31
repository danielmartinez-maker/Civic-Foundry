# Grants from the region

The region helps cities that lack something. Every 300 ticks, half a year, it looks at a city with 100 residents or more and offers money for one project.

| Project    | What counts                              | Enough | A grant asks for |
| ---------- | ---------------------------------------- | -----: | ---------------: |
| Work       | The share of the workforce with work     |    92% |   10 points more |
| Services   | The service quality in neighborhoods     |    70% |   20 points more |
| Healthcare | How well healthcare reaches homes        |    70% |   20 points more |
| Parks      | The share of residents with parks nearby |    60% |   20 points more |

**The offer.** The region picks what is furthest from enough. Less than 5 points short is close enough. If the city has just had a grant for one thing and lacks another too, the next offer is for the other. The target is a whole percent and never more than enough. The amount is $10,000 and $40 for each resident, in whole thousands, and $250,000 at most. An offer stands for 100 ticks. Nothing happens if the mayor lets it pass.

**What the mayor does.** Accepting pays half of the amount at once. The city then has 600 ticks, a year, up to the end of the month. At the end of each month the region looks. As soon as the city has reached the target, it pays the other half. The money is the city's to spend as it likes.

**Applying.** Between scheduled offers the mayor can choose employment, services, healthcare or parks in City → Grants and apply for that project. The normal thresholds still apply: at least 100 residents, and a shortfall of at least five percentage points in the named measure. An open offer, active project or unpaid debt blocks a new application. Wait at least 300 ticks after the last project ended before applying again. A successful application opens terms through the end of the following month; no cash is booked until acceptance. The award, negotiation, settlement and repayment rules are the same as for an unsolicited offer.

**Another offer.** The mayor can ask once for [more money or more time](POL07_BARGAINING.md).

**If it is not done in time.** The city pays the first half back at once. If it has too little cash, it pays what it has, and the rest at the end of each month as it can. Until that is paid, the region offers nothing new. There is no interest.

**What players see.** The City panel says what the region offers, where the city stands and how much time is left, and has the button to accept. News tell of an offer, and players can mute that. A message tells how a grant ended. The cash statement has grants under capital receipts, and what is paid back too. They are not part of the monthly settlement, so they do not change what lenders think of the city.

**Who owns it.** `engine/prism/city/src/grants.rs` owns the offer, the grant, the debt and how the last grant ended. `city/src/city/grants.rs` asks the owners of work, services, healthcare and parks how the city does. All money goes through `Treasury`.

**Saves.** An optional field, without a new format. See [the save format](SAVE_FORMAT.md#grants).

**Not there yet.** A city has one grant at a time. There are no grants for homes, transit, schools or roads, no regular transfers from the region, and no other governments to deal with.
