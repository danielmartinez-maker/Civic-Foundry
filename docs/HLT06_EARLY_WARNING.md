# Early warning of the flu

The city can pay a laboratory that looks for the [flu](HLT03_FLU.md) in sewage and clinics. It costs $800 a month, all year.

|                                   | Without   | With a laboratory |
| --------------------------------- | --------- | ----------------- |
| People know of the flu before     | 120 ticks | 180 ticks         |
| Schools and firms can close from  | 2% ill    | 1% ill            |
| Clinics vaccinate every ten ticks | 5%        | 8%                |

The laboratory alone stops nobody from falling ill. It makes [vaccinations and closing](HLT03_FLU.md) work better, and players choose those as before. Vaccinations still start in autumn, reach only those whom healthcare reaches, and end at 60% who are immune.

## Warnings between cities

The city can also agree with the other cities of the region that they warn each other. It costs $300 a month, all year. People then know of the flu 30 ticks earlier, with a laboratory or without one. Those who are ill stay at home and do not travel, so the flu reaches 60% fewer buildings at first. It still spreads from there.

## Both

**What players see.** **City → Flu → Warning** and **Other cities** have the choices, what they do and what they cost. The messages and the panel tell of the flu earlier.

**Who owns it.** `Flu` in `engine/prism/city/src/flu.rs`.

**Saves.** The optional fields [`laboratory` and `agreement`](SAVE_FORMAT.md#laboratory) in `flu`.

**Not there yet.** Other diseases, single patients, and a building for the laboratory. The numbers are first guesses.
