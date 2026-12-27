# Earthquakes

In a few years, about one in eight, the ground shakes. Nobody knows it before. It does not happen in the first two years of a city, and not at all in the sandbox.

**How strong.** Magnitudes go from 5.0 to 7.0, and strong ones are rare. The ground shakes the most at the center, which can be anywhere on the map, and half as much 40 tiles away. Soft ground shakes more than firm ground:

| Ground                 | Shaking compared with loam |
| ---------------------- | -------------------------- |
| Rock                   | 60%                        |
| Gravel                 | 80%                        |
| Sand, clay             | 110%                       |
| Soil left by rivers    | 125%                       |
| Peat, disturbed ground | 140%                       |

**What it does.**

- **Buildings** lose condition: at most 25 points of the structure and 20 each of the systems and the exterior if they are in perfect condition, and up to twice as much if they are in a bad one. Weak shaking does hardly any harm.
- **Power stations and water plants** can break, worn ones more often. Repairs take 120 ticks, as after any breakdown.
- **People** are hurt and fires start; see [People hurt by disasters](RSK01_PEOPLE_HURT.md).
- **Rubble** closes some streets for 40 ticks. Cars, buses and people on foot go around it.

**What players can do.**

- **Make old buildings safer.** In the City panel, under Earthquakes, crews of the city can work on two buildings in every 10 ticks, those at the highest risk first. It costs $5 for each square meter of floor. Safer buildings lose half as much in earthquakes and in floods, and stay that way until they are gone. The crews wait in a flood, and if the city did not pay all its bills of the last month.
- **Repair the damage afterwards.** Crews of the city do that if players choose so under [Rebuilding](RSK04_RECONSTRUCTION.md). Flood insurance does not cover earthquakes.
- **Look at the ground.** The map layer "Earthquake risk", under Services, shows how much harm an earthquake would do to each building compared with a new one on usual ground. The Inspector says of each place whether the ground is soft or firm.

**What players see.** A message tells of an earthquake when it comes, and the newspapers write of it. The City panel says how strong it was, how many streets are under rubble, and how many buildings are safer.

**An example.** The sample town has 40 buildings. An earthquake of magnitude 6.6 with its center far to the east takes 2.8 points of the condition of its buildings on average, and repairs cost about $25,000 together with older damage. To make all of them safer costs $64,480.

**Who owns it.** Nothing stores earthquakes. `Earthquake` in `engine/prism/city/src/earthquakes.rs` works out from the seed of the map and the year whether, when and where one comes. `Reconstruction` owns which buildings are safer and whether crews prepare them; see [the save format](SAVE_FORMAT.md#reconstruction).

**Not there yet.** Evacuation, tsunamis, damage to bridges and parks, buildings that collapse, and insurance against earthquakes.
