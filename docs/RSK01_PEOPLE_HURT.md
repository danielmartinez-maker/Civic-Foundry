# People hurt by disasters

[Earthquakes](RSK01_EARTHQUAKES.md), storms and [floods](RSK01_FLOODS.md) hurt people, and earthquakes also start fires. Each needs an ambulance or a fire engine like any other emergency, but many come at once.

**Who is hurt.** For each building in use, chance decides whether somebody needs an ambulance. It depends on how many live or work there; from 10 people on, it is as high as it gets:

| Disaster   | Chance for a building with 10 people or more                                                                       |
| ---------- | ------------------------------------------------------------------------------------------------------------------ |
| Earthquake | 4% for each point that the structure loses, at most 60%. A fire starts with 1% for each point, whoever is in there |
| Storm      | At most 2% in every 10 ticks                                                                                       |
| Flood      | 5% in every 10 ticks if the water there is deeper than 20 cm                                                       |

One call is for all who are hurt in a building at that time. While it is open, nobody there calls again.

**Who helps.** The same ambulances and fire engines as always. They take the longest waiting and most severe calls first, drive around rubble, fallen trees and water, and bring patients to clinics and hospitals with their beds. A disaster does not add vehicles. So a city that is short of ambulances in quiet times has none left when the ground shakes.

**What players can do.**

- **Make buildings safer** before anything happens; see [Earthquakes](RSK01_EARTHQUAKES.md). They lose half as much, so fewer people in them are hurt and fewer fires start.
- **Build enough clinics and fire stations**, not all in one place, so that streets that are blocked do not cut them off.
- **Warn people** with sirens and drills; see [Warnings](RSK01_WARNINGS.md).
- **Put up barriers** in floods, so that less water gets deep.

**What players see.** In the City panel, the part about each disaster says how many people were hurt in the last one and how many fires it started, how many of them got help and how many still wait. While somebody waits, a message says so for 100 ticks. If three or more calls were for people who were hurt, the newspapers write about that first.

**An example.** In 6,000 ticks of the sample town with 40 buildings, a storm hurt people in one building and an earthquake in two. Its only ambulance had more than ten ordinary calls waiting already, so those people waited for a long time.

**Who owns it.** `Emergencies` owns the emergencies, as before. `Casualties` in `engine/prism/city/src/casualties.rs` knows only which of them belong to the last disaster; see [the save format](SAVE_FORMAT.md#casualties). `city/src/city/casualties.rs` works out who is hurt, from the seed of the map.

**Not there yet.** Deaths, evacuation, buildings that burn down, extra ambulances from the region, wildfires, and people who are hurt on streets.
