# Tuition fees

The city can ask each student at the [college](EDU02_COLLEGE.md) for money: $5, $10 or $20 a month. A new college is free.

**Who stays away.** At $5, an eighth fewer workers want to come, at $10 a quarter and at $20 half. If more want to come than there are places, a fee can leave all places full.

**What it brings.** What students pay lowers what the college costs the city each month. It never brings more than the upkeep of the college, so a city cannot earn money with it. Fees do not pay for [research](EDU03_RESEARCH.md).

**What players see.** The Inspector says for each fee how many would come today and what they would pay, before the player asks for it. The Budget says what students pay of the upkeep.

**Who owns it.** The fee is a part of the college in `Training`, in `engine/prism/city/src/college.rs`.

**Saves.** The optional field [`tuition`](SAVE_FORMAT.md#tuition) of the college.

**Not there yet.** Fees do not come out of the savings of the students. There are no scholarships and no students from outside the city. The numbers are first guesses.
