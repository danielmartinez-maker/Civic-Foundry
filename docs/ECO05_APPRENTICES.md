# Apprentices

Many people lack the skills for the better jobs that are open. The city can pay firms that take them as apprentices.

**Who learns.** Each month as many as the smallest of these:

- 40% of those who have neither work nor skills, and 10% of those who work without skills,
- one for every 10 jobs for people with a trade that are filled, as somebody has to teach them,
- workers without skills who have not learned a trade yet.

It takes them half a year, so a sixth of them are done each month. From then on they count like graduates of the [college](EDU02_COLLEGE.md): they can take better jobs and get more done, and 2% of them stop working every two months. A city needs no college for this.

**What it costs.** $120 a month for each apprentice, with the monthly settlement. If nobody can learn, the city pays nothing. While they learn, nothing changes for the labor market: apprentices keep the job they had, or none.

**What players see.** The Economy panel, under Skilled workers, has the choice, how many learn or would learn, and what they cost.

**Who owns it.** `Training` in `engine/prism/city/src/college.rs` owns the choice and how many people have learned more. The labor market still decides who has work.

**Saves.** The optional field [`apprentices`](SAVE_FORMAT.md#apprentices) in `training`.

**Not there yet.** Wages for apprentices, trades that need more of them than others, and firms that keep those they taught. The numbers are first guesses.
