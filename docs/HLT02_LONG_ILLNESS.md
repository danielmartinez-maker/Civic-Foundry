# Long-term illness and prevention

Some residents have an illness that stays, such as asthma, diabetes or a weak heart. How many depends on how they live, and changes slowly.

**Who falls ill.** In a month, 1 of 1,000 healthy people falls ill by chance. These add to that:

| Reason                               | How much is added at most |
| ------------------------------------ | ------------------------- |
| Age, if everyone at home is a senior | Twice as much             |
| [Dirty air](ENV02_AIR.md) at home    | Three times as much       |
| [Stress](SOC04_STRESS.md)            | Twice as much             |

The best parks nearby take away a quarter of all of it. Each month, 2 of 100 who are ill get well, move away or die. So about 5 of 100 residents are ill in a quiet, clean city, and up to 20 in a bad one. Buildings that nobody counted yet start with 5 of 100.

**What it does.**

- Those who have it under control live as others do. For that they need a doctor who reaches them, and they must know of their illness. Without check-ups, 6 of 10 know.
- All others work 30% less, so firms get less done.
- Everyone who is ill goes to a doctor twice as often, so clinics fill up faster.

**Check-ups.** Players can offer them in the City panel, under Long-term illness. They cost $0.50 a month for each resident, as far as clinics reach. Doctors then know of everyone near them who is ill, and 40% fewer fall ill there. Without doctors nearby, check-ups cost nothing and do nothing.

**What players see.** The City panel says how many are ill, how many have it under control, why people fall ill, and how much work is not done. The Inspector says the same for a building, with its biggest risk. The layer "Long-term illness", under Services, shows it on the map.

**Who owns it.** `LongIllness` in `engine/prism/city/src/long_illness.rs` owns the share of the ill in each building, the check-ups and what they cost. `city/src/city/long_illness.rs` brings it the air, stress, parks and doctors at the end of each month. `City::attendance` puts the lost work together with that of the [flu](HLT03_FLU.md). See [the save format](SAVE_FORMAT.md#long-illness).

**Not there yet.** Single diseases, deaths from them, medicines, specialists and health insurance. People do not take their illness along when they move.
