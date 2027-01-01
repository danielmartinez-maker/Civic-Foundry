# Ramps and lifts

Not everybody can use steps. The city can build ramps, lifts and low curbs at streets, stops and public buildings, so that more people get to work.

**What it changes.** For every 100 workers who get to work without ramps and lifts, 105 do with them everywhere. Bad roads, traffic and long ways still keep the others at home. In a city where everybody gets to work already, nothing changes. More workers fill more jobs, and firms make more.

**How long it takes.** 40 months for all of the city. Each part helps as soon as it is done.

**What it costs.** While the city builds, $1.20 a month for each resident, and $0.20 for repairs once all is done. If the city stops, it pays nothing, and 1% of the city loses its ramps and lifts each month.

**What players see.** The City panel, under Ramps and lifts, shows how many of the workers can get to work now and with all of it done, how long that takes, and the price.

**Who owns it.** `StepFree` in `engine/prism/city/src/step_free.rs` owns whether the city builds and how much is done. The economy asks how many of the workers get to work.

**Saves.** The optional field [`stepFree`](SAVE_FORMAT.md#step-free), absent if there is nothing and the city builds nothing.

**Service reach audit.** The City panel's Ramps and lifts section can sample a selected department. The report counts every current resident (children, youths, adults and seniors) from actual households. At their home building it distinguishes zero measured coverage, partial coverage, full coverage and unknown. People without a home and missing building observations are unknown, not zero. These are the city's existing capacity-sensitive service-coverage values; ages do not imply disability, and coverage is not a count of individual visits or proof of step-free travel. The eight highest measured building shortfalls by population × (1 − coverage) link to the actual building Inspector. Links use the existing generational building identity, so demolition or replacement makes the old link refuse until resampled. Equal shortfalls are ordered by cell. The sample shows its tick and clears when another city or prior state is restored. Sampling is read-only, on demand only, and adds no save state or recurring work.

**Not there yet.** People with a disability as single residents, lifts at single stations, and actual step-free trips to shops and doctors. The numbers are first guesses.
