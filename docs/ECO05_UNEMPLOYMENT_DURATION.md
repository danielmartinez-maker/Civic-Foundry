# Estimated unemployment duration

> Since [people are persons](PER05_PEOPLE.md), the game knows of everyone since when they look for work, and the panel counts that. `unemploymentDuration` is only read from older saves, to tell people without work how long they have waited. The rest of this page describes how it was before.


The Economy panel reports the age of aggregate unemployment cohorts in simulation ticks, sampled at the 50-tick production labor clearance. Early or read-only match estimates do not change these cohorts. This is a count-based estimate, not a history of identifiable workers.

The first observation assigns its net unemployed count age zero. Later observations age retained cohorts by the elapsed ticks, add net increases to the age-zero cohort, and remove net decreases oldest-first. Equal counts imply no modeled net turnover; the model makes no claim about who was hired, migrated, or left the labor force. Ages of 1,200 ticks and above share one bounded overflow cohort. The panel shows its sample tick because interim labor reallocation can change the current unemployment count before the next scheduled sample.

Save V33 persists the cohorts and last sampled tick. V32 and earlier begin with no observed duration. The checkpoint restores the same state after a failed simulation transaction. This slice does not change training, hiring, wages, goods, cash, or workplace decisions.
