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

**Public patents.** At the college Inspector, file the next milestone only when the city already knows enough and can pay the filing fee. Each fee is posted once to the Treasury's operations account. A filing never gives instant knowledge, changes the monthly bill, or creates another factory bonus.

| Public disclosure | Knowledge required | Filing fee | Knowledge retained |
| ----------------- | ------------------ | ---------- | ------------------ |
| Workshop methods | 25% | $1,500 | 5% |
| Precision tooling | 50% | $4,000 | 10% |
| Process engineering | 75% | $9,000 | 15% |

There are at most three filings, in order and at distinct ticks. Patent status lasts twenty simulation years (12,000 ticks), with expiry derived from the original filing tick. The Economy panel keeps the public record even after expiry or college removal. Publication prevents the existing research stock from falling below the completed milestone's floor; the existing maximum 8% factory boost stays unchanged. No fee or new income is charged on expiry.

**If the college goes.** The effort ends at once; unpublished knowledge fades. A new college continues from what is left, and old disclosures still count.

**Who owns it.** `Research` in `engine/prism/city/src/research.rs` owns the effort and what is known. The treasury pays for it with the other services.

**Saves.** The optional field [`research`](SAVE_FORMAT.md#research). Older cities know nothing yet.

**Private research.** An operating manufacturer may [sponsor a bounded college research contract](EDU03_PRIVATE_RESEARCH.md) using actual firm cash.

**Not there yet.** Commercial licensing, patent royalties, competing firms' patents, laboratories as buildings, and a choice of what to look into. The prices and gains are first guesses.
