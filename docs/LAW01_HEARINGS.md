# Public hearings

Before anyone builds next to them, neighbors want to be heard. The city can hold a hearing for each private project.

**What it does.** A project that asks for a permit while the city holds hearings waits 60 ticks for its zoning step instead of 10, which is 1 month longer. Buildings that are larger than zoning wants always had a hearing, so nothing changes for them. Projects that already asked go on as before.

**What it changes.** After 3 months of hearings, residents feel heard and get angry later. They [march](POL05_PROTESTS.md) only if fewer than 30% of the adults of a district approve of the city, not 35%, and only after 5 such months in a row, not 3. If the city stops, all of that ends at once, and trust has to grow again.

**What it costs.** $300 for each new project, with the next monthly settlement, as part of the costs of services. And the city grows more slowly.

**What players see.** The City panel has the choice, how many projects wait for a permit, and what hearings change before and after the choice.

**Who owns it.** `Hearings` in `engine/prism/city/src/hearings.rs` owns since when the city holds them and the unpaid bill. `Permits` owns how long a project waits, and `Protests` when people march.

**Saves.** The optional field [`hearings`](SAVE_FORMAT.md#hearings). Older cities hold none.

**Not there yet.** Comprehensive plans, objections of single neighbors, and hearings about what the city builds itself.
