# Services that run out

## What changes for players

- **A facility only helps as many as it can.** Until now every building saw the whole capacity of the nearest facility, so one clinic seemed to be enough for a whole city. Now what a facility does for one building is gone for the others.
- **A busy fire station no longer leaves the whole city without cover.** As soon as there were more open calls than engines, access fell to nothing everywhere. Now crews that are out share their time.
- **Fleets can grow.** The Inspector of a fire station, police station, clinic, hospital, landfill or recycling center lets players choose how many vehicles it has.
- **The Inspector of a facility** says how much of what it can do is in use, and whether others nearby are left out.

## Rules

- Buildings turn to the nearest facility with something left. The shortest ways come first. Whoever finds a place full goes on to the next, and the rest of their need stays unmet.
- Access is the share of the need that someone takes care of, by how near they are. It counts as before for the quality of a neighborhood, for care and for the risk of fire.
- One unit of capacity takes care of this much need:

| Department | A unit is | Need that it takes care of |
| --- | --- | --- |
| Fire | an engine | 40, about 200 small buildings |
| Police | a unit of a station, which has 3 with 2 cars | 25, about 500 people and their shops |
| Healthcare | a bed | 1 |
| Education | a seat | 1 pupil |
| Garbage | waste in a tick | 50, as buildings make waste once a month |

- With as many open calls as units, a facility does half of what it could, and less with more.
- Pupils are sent to schools in the same way, and access to education is what comes of that. Before, it was worked out a second time, with other results. The average way to school is now that to the school they go to, and not to the nearest.

## Fleets

- From 1 vehicle to three times the usual number.
- A new one costs what it does to replace it. Those that are given away bring nothing back, and must be home.
- Each needs a crew as large as the others there, and running costs rise with the staff.
- Engines and patrol cars are what a station can do. More ambulances do not make more beds, and more trucks do not make a larger landfill.

## Saves

A facility in `services.facilities` has `vehicles` if the number is not the usual one. The format stays 2. The usual number, none, and more than fit make a save invalid. How much each facility does is measured again every 10 ticks and is not saved.

## Where it is

`engine/prism/city/src/coverage.rs` shares out what facilities can do. `Service::plan` in `services.rs` says what a facility is like with its vehicles, and `City::set_fleet` changes them.

## Who needs help

How much a building needs follows from the people who really live there, not from an average of the city:

- **Illness:** someone in good health needs little care, and someone at 55 of 100 points almost three times as much. Heat, flu and bad air add to that for everyone.
- **Crime** at homes: the share of residents who could work and have no job. For shops and factories, that of the whole city.
- **Fire:** how full the building is.

Emergencies happen by the same numbers. `Households::needy` in `engine/prism/city/src/households.rs` counts, and `needs` in `service_demand.rs` decides.
