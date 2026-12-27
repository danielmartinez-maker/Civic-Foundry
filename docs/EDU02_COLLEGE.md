# The college

A city can have one college, where workers learn what better jobs need. Pick the College tool (X) and build it on a free cell beside a road. The preview says how many workers would come now. Click the college with Inspect to see its students and to choose what it teaches and for how many.

| What        |                                 |
| ----------- | ------------------------------: |
| Building it |                         $90,000 |
| Places      |                    20, 40 or 80 |
| Upkeep      | $500, $700 or $1,100 each month |
| Classes     |                 every 100 ticks |

**Courses.** Trades teach workers with low skills what jobs for middle skills need. Degrees teach workers with middle skills what jobs for high skills need. A city chooses one of them at a time. A new college teaches trades and has 20 places.

**Who comes.** Workers with the skill that the course needs, with or without a job. A fifth of them want to come, but not those who learned the same before. If more want to come than there are places, all homes send fewer by the same share. Nobody comes from a home that no street joins to the college.

**How they get there.** Like those who go to [a festival](TOU03_FESTIVALS.md) or [a match](TOU02_STADIUM.md): on foot, by bicycle, transit or car, whatever costs them the least time and money, together with everyone else. Those who find no way that is worth it stay at home and learn nothing. Reports about how residents travel leave these trips out.

**Graduates.** Classes are every 100 ticks, which is two months, and a course takes three of them. So each visit counts as a third of a graduate. Every two months, 2% of the graduates stop working. There cannot be more graduates of a course than workers with the skill that it needs.

**Fees.** The city can ask students for money. See [Tuition fees](EDU02_TUITION.md).

**What graduates change.** They count as workers with the next higher skill, so they can take jobs that stay open because nobody has the skills. They also get more done: if all workers were graduates, a firm would get half as much more done with the same staff, and with fewer graduates that much less. A firm never does more than with a full staff, so this helps where workers are missing.

**What players see.** The Inspector shows the course, the places, how many came the last time, the upkeep, how many graduates work and how much more firms get done with them. For each course it says how many would come today and how many jobs stay open for want of that skill. The Budget names the upkeep and the graduates. Students on their way have a class as their purpose when the map follows them. The advice about missing skills in the Economy panel mentions the college.

**Why workers who have a job come too.** The first plan was only for people without work. But in the sample town, everyone who can get to a job has one, and jobs of all skills stay open. The people who are shown as unemployed cannot get to work, and a course would not change that.

**Whether it pays.** In the sample town with about 180 people, five workers came at first. After about 3,000 ticks there were 25 graduates, firms with too few workers got an eighth more done, and factories made nearly half as much again as without a college. The city itself had less money, because it gets little of what firms earn.

**What can go wrong.** Without money, on a taken cell or if there is a college already, nothing is built and nothing is paid. If the college is bulldozed, its graduates keep what they learned until they stop working. If streets are cut off or crowded, fewer students come than expected.

**Who owns it.** `Training` in `engine/prism/city/src/college.rs` owns the college and how many graduates there are. `city/src/city/college.rs` works out who wants to come. `Travel` sends them on their way and tells how many find one. The labor market in `city/src/economy/labor.rs` still decides who gets which job.

**Its picture.** `college` in `engine/prism/art/src/landmarks.rs` is the model. See [rendered sheets](art/ASSET_BIBLE.md#rendered-sheets).

**Saves.** An optional field, without a new format. See [the save format](SAVE_FORMAT.md#training).

**Not there yet.** There are no universities and no students from outside the city. Graduates do not earn more and do not look for other homes. The game counts graduates, and does not remember which resident is one.
