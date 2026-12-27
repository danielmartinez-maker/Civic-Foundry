# Early warning of the flu

The city can pay a laboratory that looks for the [flu](HLT03_FLU.md) in sewage and clinics. It costs $800 a month, all year.

|                                   | Without   | With a laboratory |
| --------------------------------- | --------- | ----------------- |
| People know of the flu before     | 120 ticks | 180 ticks         |
| Schools and firms can close from  | 2% ill    | 1% ill            |
| Clinics vaccinate every ten ticks | 5%        | 8%                |

The laboratory alone stops nobody from falling ill. It makes [vaccinations and closing](HLT03_FLU.md) work better, and players choose those as before. Vaccinations still start in autumn, reach only those whom healthcare reaches, and end at 60% who are immune.

**What players see.** **City → Flu → Warning** has the choice, what it does and what it costs. The messages and the panel tell of the flu earlier.

**Who owns it.** `Flu` in `engine/prism/city/src/flu.rs`.

**Saves.** The optional field [`laboratory`](SAVE_FORMAT.md#laboratory) in `flu`.

**Not there yet.** Other diseases, single patients, a building for the laboratory, and warnings between cities. The numbers are first guesses.
