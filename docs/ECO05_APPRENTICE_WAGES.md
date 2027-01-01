# Wages for apprentices

The city can add to what [apprentices](ECO05_APPRENTICES.md) earn. Players choose that in the City panel. It only does something if the city pays firms for apprentices, too.

**What it changes.** Half as many again want to learn a trade, of those without work and of those with a job. There still have to be enough skilled workers to teach them, and enough people who have not learned a trade yet.

**What it costs.** $80 a month for each apprentice, next to what firms get.

**What players see.** The City panel says how many would learn with and without the higher wages, and what that costs.

**Who owns it.** `ApprenticeWages` in `engine/prism/city/src/city/apprentice_wages.rs` has the choice. `Training` still owns who learned a trade.

**Saves.** The optional field [`apprenticeWages`](SAVE_FORMAT.md#apprentice-wages). Older cities add nothing.

**Not there yet.** The wages in the books of single households, and needs of single trades. The numbers are first guesses.
