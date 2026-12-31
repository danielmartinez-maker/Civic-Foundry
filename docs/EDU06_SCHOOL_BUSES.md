# School buses

Schools far from home help less. The city can run buses that bring all pupils to school. Players choose that in the City panel, under Schools.

**What it changes.** The way to school takes half as long. That helps in three places:

- Schools teach better if their pupils live near them, so more pupils finish school.
- Homes count as closer to a school. That makes the place better to live in, and families with children worry less.
- More residents like what the city does for schools.

Buses do not bring more seats. They do not help pupils whose home has no way to a school.

**What it costs.** $15 a month for each pupil with a seat, together with the bill for [meals](EDU01_ATTENDANCE.md). While schools are closed because of the [flu](HLT03_FLU.md), there are no buses and they cost nothing.

**What players see.** How long the way to school takes on average, how long it would take with buses, and the price.

**Who owns it.** `Attendance` in `engine/prism/city/src/attendance.rs` owns whether there are buses, and the bill. How far homes are from schools still comes from the measurement of the services in `engine/prism/city/src/coverage.rs`.

**Saves.** The optional `buses` in [`attendance`](SAVE_FORMAT.md#attendance).

**Not there yet.** Buses on the map and buses for single schools. [Catch-up lessons](EDU06_CATCH_UP.md) are separate. The numbers are first guesses.
