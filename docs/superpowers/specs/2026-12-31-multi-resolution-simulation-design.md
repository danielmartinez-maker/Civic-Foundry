# Design: a city of 400,000 people (SIM-01 to SIM-06)

The owner confirmed on 2026-12-31 that 400,000 people is a real target, that flows may replace the simulation of single cars, and that all of SIM-01 to SIM-06 are to be done.

## Goal

A city of 400,000 people is playable: no tick of a new city of that size takes more than 150 ms on four cores, the limit that the owner set for smaller ones. Cities stay deterministic, and players can still ask why something is as it is.

## Where the time goes

A new city of 100,000 people, 100 ticks, one run on four cores (2026-12-31):

| System | All ticks | Slowest |
| --- | --- | --- |
| Journeys and better ways | 10.3 s | 245 ms |
| Reach of services | 6.3 s | 653 ms |
| Everything else | 11.5 s | 311 ms |

With 410,000 people the first two took 194 s and 134 s for 100 ticks. One group of homes that leaves, in the smaller city, takes about 230 ms with timers in it:

| Part | About | Grows with |
| --- | --- | --- |
| Foreseeing all cars, and better ways for some | 95 ms | cars × streets ahead of each |
| Choosing ways, one trip after the other | 55 ms | trips × size of the city |
| Lists of places, costs of streets, shops, the map of transit | 60 ms | size of the city, for each group |
| What does not depend on traffic | 15 ms | trips |

## Decisions

1. **Nothing that a player only looks at changes the city.** The roadmap asks for more detail near the camera. A camera is not an edit and is not in saves, so if it chose how exactly the city is simulated, the same city would go on differently for two players. The level follows from the state of the city and from areas that a player marks, which is an edit. The camera only decides what is drawn.
2. **Three levels for traffic.** *Flow*: each carriageway has an amount of traffic, a queue at its end and an outflow, from which its time follows. *Packets*: people who leave one home for one place together, as trips are today. They keep names, weights, parking and outcomes, so nobody is lost or in two places. *Cars*: today's model, with turns at junctions one after the other, in areas that a player marks and in small cities.
3. **Drivers know the flow, not each other.** Today a planner works out where each car will be in 200 ticks. With flows, drivers use the time that each street takes now and its queue. That is what a driver with a navigation device knows, and it costs as much as there are streets.
   *Added when it was built:* today's cars already are packets. One stands for up to about ten people and waits in queues with a capacity. To move them takes about 14 ms of a tick with 100,000 people, and to foresee them 95 ms every second tick. So flows are what drivers know, and packets still move as before, which keeps queues as exact as they were. Streets with an amount of traffic only, without packets, come if 400,000 people need them.
4. **Repeated work goes first**, as that changes no city and shows what is left.
5. **Existing cities stay at the level of cars** until they are large, so small ones play as before.
6. **No new save format.** The level, marked areas and stocks are optional fields.
7. **No GPU and no new dependency.** Results of GPUs differ between machines.

## Approaches to traffic

| | For | Against |
| --- | --- | --- |
| Only flows, with shares that turn at each junction | Fastest | Loses who travels where: parking, access and "nobody is in two places" need it |
| **Packets that move through flows** (chosen) | Keeps names and sums, cost follows streets and packets | Queues are less exact than with single cars |
| Today's model with faster forecasts | No change of balance | Still grows with cars × streets ahead |

## The six items

| Item | What it is here | Changes how cities develop |
| --- | --- | --- |
| SIM-06 | Work that is repeated for each group is kept; services find who is near without a table of every facility with every building; cars look for ways on all cores at once, and shops are chosen without looking at each | No for the first two, yes for the last, in cities with flows |
| SIM-02 | Flows and packets for traffic, compared with cars in the same cities | Yes, in large cities |
| SIM-01 | One owner of levels: which area has which and why, areas that players mark, and what must add up when an area changes level | Only where levels change |
| SIM-05 | One way to match with limited room, for services, jobs and homes, with who found nothing and why | Yes |
| SIM-04 | Dirt in air and noise that spread from cell to cell, with sums that must match, and what they do to land values | Yes |
| SIM-03 | Stocks of labor, goods, capital and money for each sector, summed from firms and households, and signals from them back to prices and wages | Yes |

## What must hold

- The weight of all packets that set off is that of those on the way, arrived and failed, at every level and after every change of level.
- No carriageway lets out more than its capacity in a tick.
- A saved and loaded city goes on in the same way, with any number of workers.
- Money and goods of a sector are the sums of those of its firms.
- What an air cell loses, its neighbors, rain or the edge of the map get.

## Comparing flows with cars

The same grown cities of 10,000 and 40,000 people are played with both. Flows are accepted if, in means after the first third of the run, trips not made differ by no more than 5 points, shares of modes by no more than 5 points, people with a job by no more than 5 %, and the median commute by no more than 15 %. Otherwise the model is corrected, not the limits.

## Not part of this

- 5 to 20 million people and a million single agents, which the roadmap names as a far goal. The target is 400,000.
- Memory in browsers: a city of 410,000 people needs 4.5 GB to save and load, and a page has at most 4 GB. That needs saving in parts and is measured at the end.
