# Warnings of disasters

A city can pay for sirens that warn of disasters, and for drills in which people learn what to do. Players choose that in the City panel.

**Who learns it.** With drills, 10% more of the residents know what to do each month, up to 90%. Without them, 5% of the residents forget it each month. So a city has to begin months before something happens.

**What it changes.** Of the people who know what to do, storms and floods [hurt](RSK01_PEOPLE_HURT.md) 60% fewer, because both come with a warning. Earthquakes come without one, so they hurt only 20% fewer. Buildings are damaged as before, and as many fires start.

**What it costs.** $40 a month, and $0.10 for each resident.

**What players see.** The City panel says how many residents know what to do, how many fewer are hurt, and what sirens and drills cost. Before the first choice, it says what to expect.

**Who owns it.** `Warnings` in `engine/prism/city/src/city/warnings.rs` has the choice and the share. `City::hurt_people` asks it how likely people are hurt.

**Saves.** The optional field [`warnings`](SAVE_FORMAT.md#warnings). Older cities have none.

**Not there yet.** People who leave their homes before a flood, shelters for them, and sirens with a place and a reach. The numbers are first guesses.
