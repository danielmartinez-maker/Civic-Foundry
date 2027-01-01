# Policy areas, and tools step by step

## Policy areas

### What players do

- Pick **Policy area** (the key `:`) among the zones and drag. That makes a new area. Dragging from inside an area adds land to it. A city can have eight.
- Click a cell of the area with **Inspect** to choose its rules, or to remove it.

### Rules

| Rule                    | Choices                                                                    | What it does                                                                                                                                                                                                       |
| ----------------------- | -------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Taxes                   | 50% or 25% less, like the city, 25% or 50% more                            | Buildings and firms there pay that much of the taxes of the city. Developers, founders of firms and voters count with it.                                                                                          |
| Money for its services  | the same steps                                                             | Stations, clinics and schools that stand there get that much of the budget of their department, and cost as much.                                                                                                  |
| New buildings           | like the city, no taller than blocks and rows, only houses and small shops | Nothing larger is built there. What stands there stays.                                                                                                                                                            |
| Building code           | like the city, or withstand disasters better                               | What is built there from then on costs its owners 3% more and loses half as much in floods and earthquakes. See [Building code](RSK03_BUILDING_CODE.md).                                                           |
| Through traffic         | open to all, or drivers avoid its streets                                  | For people who choose a way for their car, a street there counts two more times the time that it takes when empty. They go around if that is worth it. Buses, trucks and fire engines drive as before.             |
| Traffic in a large city | like the city, or watched closely                                          | From 30,000 people on, drivers know how full streets are now, but not where each car will be. In an area that is watched closely, they foresee each car, as in a small city. In smaller cities it changes nothing. |
| School enrollment       | citywide or district residents only                                        | Reserve elementary and high-school seats for residents of the same painted district. School capacity and travel still apply. See [School districts](EDU01_SCHOOL_DISTRICTS.md).                                    |

- A cell belongs to one area at most. An area without land is gone.
- An area without rules changes nothing.
- Areas cannot get around the city's limits: while the region sets a least tax, lower taxes have no effect, and while the council limits taxes, higher ones have none.
- All areas together can watch 4,000 junctions. An area that would be more than that is not watched, and those with lower numbers come first. Its form and its streets say so. That follows from the streets, not from how fast a computer is, so the same city goes on in the same way everywhere.
- The Inspector of a street says what drivers know there and why, and so does the map view **What drivers know** for the whole city. What a player looks at never changes it.
- The districts of reports, petitions and marches stay as they are. They come from the map, not from players.

## Tools step by step

- Players have all tools, as before. In the City panel, under **Goals**, they can choose to get them step by step, and back at any time.
- The first tools are enough for a village. More come with 250 residents (buses, libraries, policy areas and more), 1,000 (apartments, homes above shops, hospitals and more) and 5,000 (metro, stadium, college and more). `step_of` in `engine/prism/game/src/tools.rs` has the list.
- This only decides which tools players can use. What stands in the city works in the same way, also if its tool is locked.

## Rewards

For each goal that takes a year, players choose one thing: $20 for each resident, or, if tools come step by step, the tools of the next step. Without a choice, nothing happens.

## Saves

`areas` has the `number`, the `cells` and the rules that differ from the city: `taxes`, `funding`, `isCalm`, `isWatched`, `localSchools`, `strongBuildings` and `limit`. `goals` can have `stepByStep` and `rewards`. All are absent by default, so the format stays 2. A save is refused if two areas have the same cell or number, if a cell is not on the map, if a rule is not one of the choices, or if a reward is for a goal that was not reached.

## Where it is

`Areas` in `engine/prism/city/src/areas.rs` owns the areas, and `city/src/city/areas.rs` has the edits. `Goals` in `city/src/goals.rs` owns steps and rewards. `Levels` in `city/src/levels.rs` says which level each street has. The form is in `game/src/inspect/area.rs`.

## Not yet

- Land that has to be unlocked: the whole map is there from the start.
- Names for areas, and prices or bans for parking in one.
