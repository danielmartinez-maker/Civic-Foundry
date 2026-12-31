# Courts, prison and training

When the police come to a crime in time, they catch somebody in half of the cases. Without a police station, nobody is caught. The city decides what follows for them, in the City panel.

| Choice            | How long          | Each costs a month | What it does                                                |
| ----------------- | ----------------- | ------------------ | ----------------------------------------------------------- |
| Warning           | -                 | Nothing            | They go home. This is how a city starts                     |
| Prison            | About a year      | $600               | No crimes meanwhile, but 3 of 10 come out worse than before |
| Work and training | About half a year | $200               | Up to 7 of 10 find a better life, fewer if work is missing  |

**What it does to crime.** A few people, 1 of 100 residents, do most of the crimes. Everyone in prison is one fewer of them. Those who found a better life count for 0.6 of that, and those in training for 0.3. Those who came out worse add 0.6. All together takes away up to 40% of all crimes, or adds up to 20%. Fewer crimes mean fewer calls for the police, safer neighborhoods, and residents who are happier with their safety.

**What lasts.** Prison helps at once. Three years after the city stops with it, there is a little more crime than before, as some came out worse. Training starts slowly, and what it does lasts for about three years.

**A new choice** is for those who are caught from then on. All others finish what they started, and the city pays for them until then.

**What players see.** The City panel says how much less or more crime there is than with warnings only, how many people are in prison and in training, how many found a better life or came out worse, and what it costs.

**Who owns it.** `Justice` in `engine/prism/city/src/justice.rs` owns the choice, how many people are where, and what the city owes for them. `Emergencies` tells it to how many crimes the police came. `City::find_needs` uses the result for the crimes of all buildings. The save has it in `justice`, see [Save format](SAVE_FORMAT.md#justice).

**Criminal hearing benches.** In City → Justice choose one or two judges. Each costs $2,400 per month and can hear four weighted people per month. Prison and training referrals keep the sentence in force when police reported them. They wait outside custody and do not change crime until admitted. Hearings alternate evenly between the two dockets while both have cases; either can take unused slots. Each docket can hold 100 people. Once full, extra arrivals receive warnings. Month end pays the bench and existing caseload, releases existing participants, then admits those heard; newcomers do not complete part of a sentence on their hearing day. Choosing no new hearings restores direct sentencing immediately. One paid judge clears any old cases, then payroll stops.

**Not there yet.** Civil courts, court and prison buildings, named judges and kinds of crimes.
