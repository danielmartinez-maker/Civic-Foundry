# Promises before elections

In the last six months before an election, the mayor can promise to improve one topic, such as healthcare or the cost of homes. Players choose the topic in the City panel, under Election campaign. A promise costs no money. It costs votes later if it is not kept.

**What a promise does.** It wins 3 of 100 votes in this election. Then the city has one term to make residents more satisfied with the topic, by 10 points. If they are 50% satisfied on the day of the promise, they must be 60% satisfied later.

**What follows.**

| When                                                                           | What it does         |
| ------------------------------------------------------------------------------ | -------------------- |
| Until the election                                                             | Wins 3 of 100 votes  |
| After it, while residents are satisfied enough                                 | Wins 4 of 100 votes  |
| After it, while they are not                                                   | Nothing at first     |
| In the six months before the next election, and on its day, while they are not | Costs 8 of 100 votes |

The city looks at it at the end of each month, so a promise that was kept can also break again. After the second election, voters forget it.

**What cannot be promised.** There is one promise at a time. Topics that nobody can judge yet, or with which residents are already more than 90% satisfied, cannot be promised. Cities with fewer than 100 adults do not vote.

**What players see.** What a promise about the topic would win and cost, how satisfied residents must be, and how it goes.

**Who owns it.** `City::promise` in `engine/prism/city/src/city.rs` holds the promise; its rules are in `engine/prism/city/src/promises.rs`. How satisfied residents are still comes from public opinion. A promise only changes votes.

**Saves.** The optional field [`promise`](SAVE_FORMAT.md#promise), absent if voters wait for nothing.

**Not there yet.** Promises of opponents, promises about certain buildings, and newspapers that write about broken promises. The numbers are first guesses.
