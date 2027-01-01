# Graduates who leave

A city can teach its workers at the [college](EDU02_COLLEGE.md), in firms as [apprentices](ECO05_APPRENTICES.md), or help [people with skills](EDU04_RECRUITING.md) to move in. But without jobs that need what they know, some of these graduates move to other cities.

**Who has no fitting job.** The labor market counts how many workers have middle and high skills, and how many jobs need those. If there are more workers than jobs, the rest have no fitting job. They may do simpler work or none. Among them are as many graduates as there are among all workers with that skill.

**Who leaves.** Each month, a tenth of the graduates without a fitting job. People with less skills take their homes, so the city has as many residents as before, but loses what it paid for their learning. If there are enough jobs, nobody leaves.

**What a city can do.**

- Get firms that need skills, and teach only as many as those can use. The Economy panel and the college say how many jobs stay open.
- **Pay them to stay.** In the Economy panel, under Skilled workers, the city can pay $50 a month to each graduate without a fitting job. Then only a quarter as many leave. That helps if jobs for them come soon. Otherwise it costs money each month.

**What players see.** The Economy panel says how many graduates find no fitting job, how many of them leave each month with and without help, and what the help costs.

**Who owns it.** `Training` in `engine/prism/city/src/college.rs` owns the number of graduates and the choice. `city/src/city/brain_drain.rs` works out who leaves, from the last report of the labor market.

**Saves.** The optional field [`stayGrants`](SAVE_FORMAT.md#stay-grants) in `training`.

**Not there yet.** Firms that sell what research finds, and newcomers who leave because of homes or services. The numbers are first guesses.
