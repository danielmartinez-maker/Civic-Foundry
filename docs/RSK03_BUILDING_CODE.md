# Building code

The city can require that new buildings withstand floods and earthquakes better. Players choose it in the City panel, under Earthquakes, at "New ones".

**For a part of the city.** A [policy area](GAM02_POLICY_AREAS.md) can have the code alone, for example beside a river or on soft ground. Then only what is built there costs 3% more and is stronger. If the city has the code too, nothing costs twice. A building that began under the code of an area is stronger when it opens, even if the area has other rules or is gone by then.

**What it changes.** Buildings that are planned and open while the code holds lose half as much in floods and earthquakes, and cost half as much to insure, like those that crews made [stronger](RSK04_RECONSTRUCTION.md). They stay that way until they are gone, also if the city drops the code.

**What it costs.** It costs 3% more to build. Owners pay for that, not the city, so developers start fewer projects where they earn little. To make a building stronger later costs the city $5 for each square meter instead.

**What stays.** Older buildings do not change. Crews can make them safer; see [Earthquakes](RSK01_EARTHQUAKES.md). A building that opens after the city dropped the code is a usual one.

**Who owns it.** `Reconstruction` in `engine/prism/city/src/reconstruction.rs` owns since when the code holds and which buildings are stronger. The conditions of a lot tell developers what it costs to build.

**Saves.** The optional `strictSince` in [`reconstruction`](SAVE_FORMAT.md#reconstruction), absent without the code, and `strongSites` there for what is being built in such areas. `strongBuildings` is a rule of `areas`.

**Not there yet.** Insurance that owners buy, and cover for power stations, water plants, roads and parks. The numbers are first guesses.
