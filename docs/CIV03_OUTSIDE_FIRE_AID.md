# Fire crews from other towns

A city can agree with other towns that their fire crews come when it has nobody to send. The choice is in the City panel, above Storms.

**When they come.** A crew is at a fire 30 ticks after it broke out, if no fire engine of the city was sent to it by then, and if a street leads from there out of the city. The city's own stations always go first, also [those of other districts](CIV03_DISTRICT_FIRE_AID.md). The crew stays until the fire is out, even if the city sends an engine later or ends the agreement. Without any help, a fire goes on until the building is ruined, and spreads.

**What it costs.** $40 a month for the agreement, and $350 for each fire that they come to. The city pays at the end of the month, with its other services. So it is cheap for a small town without a fire station, and dear for a big city that saves on them.

**What players see.** When crews come, how many fires they fight now, how many they came to this month, and what this costs.

**Who owns it.** `FireAid` in `engine/prism/city/src/fire_aid.rs` owns the agreement, the calls that such crews answer, and the bill. `Emergencies` still owns the fires.

**In saves.** `fireAid`; see [the save format](SAVE_FORMAT.md#fire-aid).

**Not there yet.** Crews that drive through the streets, police and ambulances from other towns, towns that are busy themselves, and crews that your city sends to others for money. The numbers are first guesses.
