# Tolls that follow traffic

Toll points can ask more where it is busy. In **City → Toll changes**, players choose whether tolls never change or follow traffic. It is one choice for all [toll points](ARCHITECTURE.md#road-tolls). New cities and older saves have tolls that never change.

**What cars pay.** A point looks at the street that a car comes from, in the direction in which it drives:

| How full the street is | Price               |
| ---------------------- | ------------------- |
| Below 25%              | Half the toll       |
| 25% to 75%             | The toll            |
| 75% or more            | Twice the toll      |

So the two directions of a street can cost different amounts. How full a street is counts cars, trucks, transit and service vehicles in that tick, as the map of traffic does. Trucks, transit and service vehicles still pass free.

**What drivers do.** They see the prices of the moment when they choose how to travel and which way to take, and when they look for a better way. They pay what a point asks when they pass it, which can be more or less than they saw. Residents do not leave at certain hours in this game, so there are no prices by the time of day.

**What it brings.** Most streets of a small town are quiet, so the city earns less. In one run of the living starter town for 3,000 ticks, with a point on every sixth road cell, a toll of $2 brought in $79 each month, and $44 if it followed traffic. Congestion hardly changed there. It is meant for cities with busy streets next to quiet ones.

**What players can read.** The City panel says the three prices. The Inspector says what a point asks now.

**Who owns it.** `Tolls` in `engine/prism/city/src/tolls.rs` owns the choice, as it owns the points and the rate. `Traffic` still owns how full streets are. Prices are worked out when somebody asks, and nothing is stored.

**Saves.** `followsTraffic` in the field `tolls`, absent if prices never change. See [the save format](SAVE_FORMAT.md#road-tolls).

**Individual limits.** [Point maximums](TRN05_POINT_CAPS.md) apply after the traffic multiplier. Prices that change slowly and time-of-day travel schedules remain open. The multiplier values are first guesses.
