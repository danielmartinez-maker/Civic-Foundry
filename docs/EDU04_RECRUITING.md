# Skilled newcomers

Some jobs stay open because nobody in the city has the skills. The city can teach its workers at the [college](EDU02_COLLEGE.md), or help people who have the skills already to move there. It can also pay firms that take [apprentices](ECO05_APPRENTICES.md).

**Who comes.** Each month, for trades and for degrees:

- a quarter of the jobs that stay open for want of that skill,
- but no more than 2% of the workers with the skill below it,
- and never more than there are such workers.

They move into homes instead of others who know less, so the city has more skills and not more people. From then on they count like graduates of the college: they can take better jobs and get more done, and 2% of them stop working every two months.

**What it costs.** $600 for each who comes, with the monthly settlement. If no such jobs are open, nobody comes and the city pays nothing.

**What players see.** The Economy panel, under Skilled workers, has the choice, how many jobs stay open, how many would come each month and what they cost.

**Who owns it.** `Training` in `engine/prism/city/src/college.rs` owns the choice and how many people have learned more. The labor market still decides who gets which job.

**Saves.** The optional field [`recruits`](SAVE_FORMAT.md#recruits) in `training`.

**Not there yet.** Firms that sell what research finds. [Graduates leave](EDU04_GRADUATES_LEAVE.md) where no jobs need them. The numbers are first guesses.
