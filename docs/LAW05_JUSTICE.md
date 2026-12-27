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

**Not there yet.** Civil courts, courts and prisons as buildings, kinds of crimes, and judges.
