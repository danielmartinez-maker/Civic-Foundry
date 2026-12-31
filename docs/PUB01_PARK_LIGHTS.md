# Lights in parks

The city can light all its [parks](PUB01_PARKS.md) at night.

**What it does.** Homes near parks need the police less often: up to 15% less where parks are worth all they can be to the people who live there. A park that is crowded, or that nobody looks after because the city does not pay its bills, helps less. Shops and factories are as safe as before.

**What it costs.** $40 a month for each park, with the upkeep of parks. Parks that are built later get light too.

**What players see.** The City panel, under Parks at night, has the choice, what it costs for all parks and how much less the police have to do at homes.

**Who owns it.** `City` keeps whether parks have light. `engine/prism/city/src/city/park_lights.rs` works out what it costs and changes.

**Saves.** The optional field [`parkLights`](SAVE_FORMAT.md#park-lights).

**Not there yet.** The map does not show the lights, single parks cannot be chosen, and nobody uses a park longer because of them. The numbers are first guesses.
