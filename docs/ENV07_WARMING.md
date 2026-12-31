# A warmer climate

The region around the city gets a little warmer each year: 0.05 °C, up to 2.5 °C after 50 years. Extreme weather becomes more likely, so what a city needs in its first years may not be enough later.

**What changes.** For each degree, heat waves, droughts, storms and floods come 20% more often than in the first year. After 10 years this is 10%, after 50 years 50%. Heat waves are also hotter by as much as the region is warmer. Whether something comes in a year still follows from the seed of the map and the year, so forecasts stay right. The flu, earthquakes and [bad times in the region](REG05_SLUMPS.md) do not follow the climate.

**Difficulty.** Hard and easy cities warm alike. In the sandbox the climate stays as it is.

**What a city can do.** One city cannot stop it. It can get ready: [cooling centers](RSK01_HEAT_WAVES.md) and trees against heat, water from several sources against [droughts](RSK01_DROUGHTS.md), crews for [storms](RSK01_STORMS.md), and banks and insurance against [floods](RSK01_FLOODS.md).

**What players see.** The City panel says under Weather how much warmer the region is than in the first year, and how much more often extreme weather comes.

**Who owns it.** `Fate` in `engine/prism/city/src/weather.rs` decides what comes in which year, also the warming. Nothing is saved.

**Not there yet.** Usual summers and winters that get warmer, seas that rise, emissions of the city that matter for its own climate, and a choice of how fast it warms. The numbers are first guesses for a game, not a forecast.
