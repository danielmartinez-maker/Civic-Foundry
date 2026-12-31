# Building code

The city can require that new buildings withstand floods and earthquakes better. Players choose it in the City panel, under Earthquakes, at "New ones".

**What it changes.** Buildings that are planned and open while the code holds lose half as much in floods and earthquakes, and cost half as much to insure, like those that crews made [stronger](RSK04_RECONSTRUCTION.md). They stay that way until they are gone, also if the city drops the code.

**What it costs.** It costs 3% more to build. Owners pay for that, not the city, so developers start fewer projects where they earn little. To make a building stronger later costs the city $5 for each square meter instead.

**What stays.** Older buildings do not change. Crews can make them safer; see [Earthquakes](RSK01_EARTHQUAKES.md). A building that opens after the city dropped the code is a usual one.

**Who owns it.** `Reconstruction` in `engine/prism/city/src/reconstruction.rs` owns since when the code holds and which buildings are stronger. The conditions of a lot tell developers what it costs to build.

**Saves.** The optional `strictSince` in [`reconstruction`](SAVE_FORMAT.md#reconstruction), absent without the code.

**Not there yet.** Codes for parts of the city, insurance that owners buy, and cover for power stations, water plants, roads and parks. The numbers are first guesses.
