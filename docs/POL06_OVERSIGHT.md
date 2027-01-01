# Fraud, scandals and oversight

Now and then, an official in city hall starts to keep a part of what the city pays. Somebody finds out sooner or later: auditors, or newspapers.

**How it starts.** Each month, that has a chance of up to 4%. It grows with what the city costs to run, up to $5,000 a month, and is half as high with auditors. It only happens in cities that are large enough for newspapers.

**What players notice.** From then on, the city pays 4% more to run than it should. The City panel, under City hall, and the budget call that costs that nobody can explain.

**Who finds it.**

- **Auditors** cost $100 each month, and 2% of the running costs. They find a fraud with a chance of 25% each month. Half of the money comes back, and nobody hears of it.
- **Newspapers** find it with a chance of 5% each month, or 10% if the [books of the city](MED01_NEWSPAPERS.md) have been public for two months. Then there is a scandal, and 5 of 100 voters turn against the mayor.

**What the mayor can do.** After three months it is clear what happened. With a chance of 50%, reporters find a proof by then.

| Answer      | At once                                   | If there is a proof     |
| ----------- | ----------------------------------------- | ----------------------- |
| Admit it    | 3 of 100 votes and half of the money back | It is over              |
| Deny it     | 2 of 100 votes back                       | 7 of 100 votes are gone |
| Say nothing | Nothing                                   | 2 of 100 votes are gone |

**Going to court.** When auditors, the mayor or reporters have shown who took the money, the city can sue them once. Lawyers cost $100 and 10% of what is still gone. After four months, judges decide at the end of a month. With a chance of 60%, the city gets 80% of that money back, and 2 of 100 voters trust the mayor again. Otherwise, it gets nothing. So a trial over a small sum is not worth it. Nobody can be sued for a fraud that was never proven.

**How trust comes back.** Each month, 2 of 1,000 voters forgive the mayor, and twice as many if the city pays auditors. Scandals never cost more than 15 of 100 votes. They count in elections and in [referendums](POL05_REFERENDUMS.md), but do not change what people think of parks, homes or anything else.

**What players see.** The City panel says what nobody can explain, what auditors cost, what a scandal costs in votes, what each answer does, and what a trial costs and can bring. A message comes with a scandal and when it ends, and newspapers write about it.

**Who owns it.** `Oversight` in `engine/prism/city/src/oversight.rs` owns the fraud, the scandal and the distrust. `city/src/city/oversight.rs` runs it at the end of each month. The money is part of the operating costs that `budget.rs` settles. Chances follow from the map and the month, so the same city always has the same future. See [the save format](SAVE_FORMAT.md#oversight).

**Not there yet.** Officials with names, fraud in single contracts or buildings, and mayors who take money themselves.
