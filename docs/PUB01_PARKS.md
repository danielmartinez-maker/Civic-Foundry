# Parks

Players build parks beside roads, on free land without a zone. The toolbar has a group for them, and the keys are K, J and O.

| Park         |   Price | Upkeep each month | Walk, in road cells | Room for people | Worth while there is room |
| ------------ | ------: | ----------------: | ------------------: | --------------: | ------------------------: |
| Pocket park  |  $4,000 |               $30 |                   6 |             120 |                       40% |
| Playground   |  $7,000 |               $55 |                   9 |             240 |                       50% |
| Sports court | $11,000 |               $80 |                  13 |             420 |                       50% |

**Who a park serves.** People walk along streets, so a home that is close but not joined by streets has nothing of a park. Residents who can walk to more than one park spread over them evenly. A park with more visitors than room is worth less to each: twice as many visitors, half the worth. If the city cannot pay its bills, all parks are worth less by the share that is unpaid.

**Visitors of hotels.** People who stay in a [hotel](TOU01_HOTELS.md) go to the parks within a walk of it, like those who live there. They take room and wear the parks down, so a park beside a large hotel can be crowded even where few people live. The Inspector tells how many of its visitors come from hotels.

**What that does.** The worth of all parks within a walk adds up to 100% at most, and raises the quality of a residential neighborhood by up to 0.25. Rents, the value of land, where people choose to live and what developers build follow from that quality. The average over all residents adds up to 0.05 to how attractive the city is to newcomers. Parks do not make up for missing power or water.

**Light.** The city can light its parks at night, which makes homes near them safer. See [Lights in parks](PUB01_PARK_LIGHTS.md).

**Programs.** The city can offer sports and classes there. See [Programs in parks](PUB01_PARK_PROGRAMS.md).

**What players see.** The Inspector shows the visitors, the room, the walking distance, the worth and the upkeep of a park, and the parks near a home. The layer **Services → Parks within a walk** shows the worth for each home and the visitors of each park. The cash statement has the upkeep of all parks. Bulldozing a park gives no money back. The street in front of a park cannot be removed while no other leads there.

**Who owns it.** `engine/prism/city/src/parks.rs` owns where parks are and works out who uses them. Nothing about their use is stored: it follows from the parks, the streets, the residents and the bills. Parks are drawn with the pictures that used to be scenery. The playgrounds, courts and pocket parks that stood beside roads without any use are gone, so all that looks like a park is one. Picnic tables, fitness bars, bicycle stands, trailheads and dog runs remain as scenery.

**Saves.** Two optional fields, without a new format. See [the save format](SAVE_FORMAT.md#parks).

**Not there yet.** Nobody makes a trip to a park, so parks do not change traffic. There are no larger parks, plazas, pedestrian streets or vendors. Parks wear since [Parks that wear](PUB01_PARK_WEAR.md).
