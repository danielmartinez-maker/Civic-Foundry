# Research at the college

A city with a college can pay researchers there. What they find out helps factories.

**How it works.** Players choose an effort in the Inspector of the college.

| Effort  | Each month | Factories make more, in the end |
| ------- | ---------- | ------------------------------- |
| None    | $0         | 0.0%                            |
| Small   | $1,500     | 2.4%                            |
| Large   | $4,000     | 5.2%                            |
| Leading | $9,000     | 8.0%                            |

Knowledge comes closer to its goal by 2% of the gap each month. So after a year a city has about a fifth of what an effort brings, and after three years half. If the effort ends, knowledge fades just as slowly.

**What it changes.** Factories make more from the same work, on top of [clusters](IDN01_CLUSTERS.md) and [what the city is known for](IDN04_SPECIALTIES.md). Shops and warehouses do not.

**If the college goes.** The effort ends at once, and what is known fades. A new college starts from what is left.

**Who owns it.** `Research` in `engine/prism/city/src/research.rs` owns the effort and what is known. The treasury pays for it with the other services.

**Saves.** The optional field [`research`](SAVE_FORMAT.md#research). Older cities know nothing yet.

**Not there yet.** Patents, firms that pay for research, laboratories as buildings, and a choice of what to look into. The prices and gains are first guesses.
