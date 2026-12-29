# Heating

Buildings need heat when it is cold outside. Heating plants send it through pipes along the streets, as [power](UTL11_POWER_LINES.md) and [water](UTL11_PIPES.md) flow. Whoever gets none uses power for heaters.

## What changes for players

- **Winter costs power.** Homes, shops, offices and services need heat below 15 °C. Without heating plants, power stations have to give more in winter, as they do for cooling in summer. Factories need none.
- **Old walls let more heat out.** A building of 50 years needs almost twice as much heat as a new one. Renovations make it need less again.
- **Heating plants are new.** One costs $14,000 and is among the utilities (key `'`). It takes load off power stations, and burns less gas for the same heat.
- **A blackout in winter makes people cold.** Those in cold homes fall ill more often and are under more stress. Heat from plants keeps them warm without power.
- **The game says where.** Services have the view "Heating", and the inspector of a building says what it needs, how much comes from plants and whether it is cold.

## Rules

| Rule                             | Number                                                                           |
| -------------------------------- | -------------------------------------------------------------------------------- |
| Heat for each degree below 15 °C | 3% of the power that a building uses anyway, at most 60% in all                  |
| Walls                            | 0.7 times that if new, 1 at 25 years, 1.3 from 50 years on, by the effective age |
| A plant                          | Up to 240 units, $60 each month and $0.40 for each unit that it sends            |
| Pipes                            | 120 units along local streets, 300 along collectors, 800 along arterials         |
| Carbon dioxide                   | 0.25 t for each unit in a month, half of what power from gas emits               |

- Services come first where pipes are full, then homes, shops and offices.
- Plants work each time power is shared out, every 10 ticks. What they do not deliver is added to the demand for power.
- A building is cold by the share of its heat that neither plants nor heaters give, and by how much heat it needs. The coldest home harms people as much as air that is 80% as bad as the worst.
- A city that does not pay all its bills has less gas for its plants.

## Saves

`heating` is new and optional. It has the `plants`, and the buildings that were `cold` when power was last shared out, each row by row. It is absent if there are neither. `carbon.lastMonth.heating` has the tonnes of heating plants and is absent at 0. The format stays 1. Plants where none can be, two in one place, cells off the map or cold that cannot be make a save invalid.

## Where it is

`engine/prism/city/src/heating.rs` has the rules and `engine/prism/city/src/city/heating.rs` what the city does with them. `City::rate_utilities` sends heat before it shares out power, and finds out who is cold after that.
