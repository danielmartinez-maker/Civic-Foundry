# PRF-03: ticks of grown cities

The benchmarks play a city of 40,000 people for its first months, when all firms open in one tick and few people drive. This looked at such a city after 1,050 ticks, with 48,000 cars on their way.

## What was slow

- Drivers who are held up look for a better way. Of 2,283 who looked in one tick, 269 found one. Those who found none took 92% of the work, because they looked at much of the city before they gave up.
- For each order that waits, the city looked how far trucks drive from every firm with enough stock, also from those that could never be the cheapest. That took a second every 100 ticks.
- The search for the most water that pipes can carry began at the source for each building, and so do power, sewage and heating.
- New firms looked for workers in all homes nearby, also where nobody is without work.

## What it does now

- Drivers lose patience as they do when they plan a trip: `PATIENCE` in `city/src/planner.rs`. Of the 269 with a better way, 262 still find one, with 99.6% of the time that all of them saved.
- `Economy::send_waiting` begins with the senders that could be the cheapest, if trucks drove straight to the buyer on the fastest street. It stops once no other can be cheaper. The choice is the same.
- `city/src/flow.rs` looks backwards from the sink, stops at the source, and goes on where a pipe became full. A test compares it with a simple search on 300 random networks.
- `city/src/economy/labor.rs` lists only homes where somebody has no work at the start.

Only the first of these changes what happens in a city, and only where streets are jammed. It leaves the recorded futures as they were, as their cities have no such jams.

## Measurements

The city above for 110 ticks, native, on a shared four-core cloud machine. Two runs each, in turns.

|                          | Before             | After              |
| ------------------------ | ------------------ | ------------------ |
| Mean tick                | 400 and 456 ms     | 292 and 289 ms     |
| Slowest tick             | 2,324 and 2,812 ms | 1,736 and 1,616 ms |
| Journeys, mean           | 192 and 218 ms     | 142 and 140 ms     |
| Needs for services, mean | 74 and 86 ms       | 49 and 48 ms       |
| Economy, slowest         | 1,045 and 1,260 ms | 116 and 115 ms     |
| Water supply, slowest    | 276 and 360 ms     | 88 and 88 ms       |

## Whole people

Those who are still in a car do not leave home again. Until now everyone in their building stayed out in part for that: where three of four workers were on the road, a quarter of each of the four set off, in cars of their own. So 48,000 cars had only 29,000 people in them.

Now those who are on the way to a workplace are taken off those who work there, and the others leave as whole people (`City::leaving_homes` in `city/src/city/travel.rs`). Pupils stay shares, as attendance is one.

|                                                  | Before | After  |
| ------------------------------------------------ | ------ | ------ |
| 40,000 people, 400 ticks later: cars             | 56,202 | 45,308 |
| The same: people in them                         | 31,308 | 29,468 |
| The same: mean time for journeys                 | 200 ms | 144 ms |
| 10,000 people, 2,500 ticks later: cars           | 16,889 | 11,924 |
| The same: people with work at a firm or the city | 1,691  | 1,934  |
| The same: average quality of journeys            | 0.233  | 0.249  |

One run each, both versions at the same time. This changes how cities develop, so `futures.txt` was recorded again.

## The end of a month

Every fifth month firms settled, a month ended and land was sold in one tick. Land is sold 30 ticks earlier now, in a round of its own. Each lot also was compared with every abandoned building of the city; now only those in rows nearby are looked at, which gives the same numbers.

A grown city of 10,000 people for 300 ticks, two runs each, in turns:

|                     | Before           | After            |
| ------------------- | ---------------- | ---------------- |
| Slowest tick        | 480 and 473 ms   | 257 and 247 ms   |
| Slowest usual month | 316 and 311 ms   | 255 and 241 ms   |
| Mean tick           | 40.2 and 39.5 ms | 37.1 and 36.3 ms |

Cities develop differently, as their owners decide at another time, so `futures.txt` was recorded again.

Power and water were also rated twice at the end of a month, for services and for the budget, with the same result. Now they are rated once. That saves 15 ms of a month's end in the same city, and changes no city.

## Jams

Most of the time goes to cars, and most cars stood in a jam that never ended. In the grown cities about three of four cars waited at a junction, and there were more cars on the streets than people in the city.

One reason was that cars still had parts of people in them: how many of a trip go by car is an average, such as 0.3. A full street lets one more car in now and then, so that a jam can end. If that is a tenth of a person, it never does. Now such a trip is one car with one person in three of ten cases, and no car in the others. On average as many people drive as before.

Two cities whose streets were emptied first, one run each:

|                                  | Before  | After   |
| -------------------------------- | ------- | ------- |
| 10,000 people, after 1,200 ticks |         |         |
| Cars on the streets              | 9,624   | 6,421   |
| Slowest journeys in a tick       | 155 ms  | 90 ms   |
| Mean tick                        | 30.7 ms | 25.9 ms |
| Trips that nobody makes          | 36%     | 30%     |
| People with a job                | 2,454   | 2,403   |
| 40,000 people, after 400 ticks   |         |         |
| Cars on the streets              | 25,742  | 21,012  |
| Mean time for journeys in a tick | 91 ms   | 70 ms   |

### What drivers did not know

People chose between a car and other ways by how long the streets take, without the queues at junctions. In the city of 10,000 people they expected 52 ticks where 127 were needed (medians). What the planner of ways foresees is close: 119 ticks. And they leave even if a trip takes longer than it is of use.

Both are put right now: the time of a car is what the planner foresees, with the queues, and nobody leaves if every way takes too long.

- **Access.** It is measured by the times that people expect, which are longer now. So its scale changed with them: a job is as good as out of reach from 360 ticks on instead of 240, and a shop from 270 instead of 180. Among scales of 1.5, 2, 2.5, 3 and 4 times the old one, 1.5 keeps access as it was.
- **Patience.** People go to work through a bad jam, but not to the shops. Workers stay at home from 720 ticks on and shoppers from 405. If both gave up at 360 and 270, 45% of the ways to work were not made in the city of 40,000 people.

Means after the first third of 3,000 ticks (10,000 people) and 2,400 ticks (40,000), one run each:

|                        | Before | 360 and 270 | 720 and 405 |
| ---------------------- | ------ | ----------- | ----------- |
| 10,000 people          |        |             |             |
| People with a job      | 2,162  | 2,285       | 2,370       |
| Ways to work not made  | 30%    | 37%         | 19%         |
| Ways to shops not made | 36%    | 50%         | 40%         |
| Ways to work by car    | 40%    | 25%         | 30%         |
| 40,000 people          |        |             |             |
| People with a job      | 8,126  | 8,500       | 9,580       |
| Ways to work not made  | 28%    | 45%         | 28%         |
| Ways to shops not made | 39%    | 47%         | 38%         |
| Ways to work by car    | 41%    | 20%         | 19%         |

Those who do not drive walk or cycle. Nobody rides public transport in these cities, so where it is too far for that, people without a car have no way, before as after.

## Who serves whom

Every ten ticks each building looks for the nearest fire station, police station, clinic and school with room left. Whenever one was full, the building asked all others again, with the way to each. With 40,000 people most are full, so many asked again and again. Now each way is looked up once, and full ones are not asked, as they have nothing to give later either. The results are the same: a test compares them with the old rule in 300 random towns.

Needs for services take about 225 ms instead of 410 with 40,000 people.

These two times, unlike all others above, are from the optimized build that players use. The tests' build, in which the others were measured, takes 10 to 30% longer for slow ticks.

## Smaller groups

Homes left in 10 groups, one every ten ticks. Of the 500 ms that this took with 40,000 people, only about 50 did not depend on how many leave. So there are 50 groups now, one every second tick. Each home still sends out trips once in 100 ticks, and each driver looks for a better way as often as before.

To choose schools took a third of what was left, as each group did that anew for all pupils of the city. Now everyone goes to the school that was found for them when services were measured, until that is done again ten ticks later. Saves keep it in the optional `schoolRuns`.

|                             | Before | After  |
| --------------------------- | ------ | ------ |
| 40,000 people: such a tick  | 502 ms | 153 ms |
| 40,000 people: mean of all  | 129 ms | 153 ms |
| 10,000 people: slowest tick | 340 ms | 235 ms |
| 10,000 people: with a job   | 2,200  | 2,145  |

The mean grows, as where all cars go is foreseen five times as often. Times for 40,000 people are from the optimized build, after old cars were taken off the streets; the others are from the build of the tests, as means of four parts of 2,000 ticks.

## Rounds in two parts

A round of ten ticks began with everything at once: services, what is near, developers and water. Developers and what is near have a tick of their own now, four ticks later, and land is sold six ticks later than before, when nothing else that takes long happens. What they read is in saves, so a city that was loaded in between goes on in the same way.

The end of a month stays where it is: many dates in saves must be multiples of 50 ticks. Births and illness stay in a round too, as they read what only that tick knows.

| Optimized build, slowest usual ticks | Before        | After             |
| ------------------------------------ | ------------- | ----------------- |
| 40,000 people: a round               | 450 ms        | 340 to 375 ms     |
| 40,000 people: land market           | 715 to 770 ms | 400 to 440 ms     |
| 40,000 people: the longest           | not measured  | 1,190 to 1,270 ms |
| 10,000 people: the longest           | not measured  | 131 to 154 ms     |

So with 10,000 people the longest tick is about at the goal of 150 ms. With 40,000 it is far from that.

## Firms that close

When firms settle, every 250 ticks, some close, and what they ordered or were to send is cancelled. For each of them, all orders of the city were looked through again. Now that is done once for all firms that closed. The longest tick with 40,000 people takes about 740 ms instead of 1,130 in the optimized build, and nothing else changes: both builds save the same city after 300 ticks.

## One plan for the water

Utilities are rated with a plan of where water flows, and later in the same tick water flows by a plan of its own. Both are the same unless something changed in between. So the first one is kept until water flows, with all that it depends on: buildings, plants, roads, dirty ground, drought and groundwater. If any of that is different then, there is a new plan. Water supply takes 18 ms instead of 70 with 40,000 people, and a round about 290 instead of 340. Both builds save the same city.

## Cars and pipes are read faster

Opinions and protests of a month ask many times which cars are on which street. That list is now kept until a vehicle changes, so an end of a month takes about 20 to 30 ms less with 40,000 people. The search for ways through pipes and lines reads what it needs from one place in memory, about 15 ms less in a round. Both builds save the same city.

## Services in a tick of their own

How well services reach each building was found out at the end of each round, together with power, water, emergencies and, every fifth time, all that happens in a month. Now it is found out in the eighth tick of the round. Saves had what comes from it before, so a loaded city goes on in the same way. What waste, emergencies and crews do stays at the end of the round, as their dates are there.

With 40,000 people, a round takes about 160 ms instead of 310 on the same machine, an end of a month about 580 instead of 770, and the eighth tick about 140. Services are measured with the water of the round before, and whoever builds or tears down waits as long as before until that counts.

## What can leave the end of a month

It was tried for eight of the larger parts of a month what happens if they run in another tick:

| Part                                  | What stands in its way                                                                                                                 |
| ------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Wear of buildings, goals              | Nothing. They run in tick 16 of a month now, which takes 10 to 40 ms off its end with 40,000 people                                    |
| Prices of homes, moves                | They run 6 ticks later now, see [below](#moves-after-the-end-of-a-month)                                                               |
| Property, household money             | What owners paid and what they own is checked against the end of the last month when a save is loaded, so older saves would be refused |
| Leaving because of stress, newspapers | Saves are refused if the dates of these are not at the end of a month                                                                  |
| Protests                              | Streets close and open at the end of a month                                                                                           |

## Asked once, and remembered

- Newspapers, elections, petitions, protests and others each worked out how satisfied everyone is when a month ends. Now everyone is asked once, and all of them use the answers.
- The land market tried for every building what fits on its parcel joined with those beside it, about 60% of its time. That only depends on the survey, so it is kept until streets or zones change it. With 40,000 people, the land market takes about 190 ms instead of 390, but for the first one after loading a city or changing its parcels.

Both builds save the same city.

## Moves after the end of a month

Homes were priced twice when a month ended, and people moved right after the budget. Now the budget uses the prices that homes had last, usually from when developers looked for places six ticks before. Six ticks after the end of the month, homes get new prices and people move. Money comes in and is paid at the same time as before.

Saves have the prices of homes now, `homePrices`. Before, a city that was loaded worked them out anew, so nothing that reads them could run at another time than they were quoted.

With 40,000 people, in two runs each of 510 ticks by turns:

| Ticks                                | Before         | After          |
| ------------------------------------ | -------------- | -------------- |
| Ends of months                       | 423 and 412 ms | 308 and 303 ms |
| Ends of months in which firms settle | 446 and 437 ms | 374 and 395 ms |
| The new tick with moves              |                | about 108 ms   |

## Births and illness between rounds

Births and deaths, illness and attendance at schools ran in the tick of a round, 20 ticks before the end of a month. That was needed when a loaded city measured anew how well homes are served, but saves have that now. So they run 6 ticks later, when little else happens. With 40,000 people, that tick took about 260 ms and takes about 130 now.

A check of this found an older mistake: **a grown city that was saved and loaded went on in a slightly different way.** Travelers read how full streets are from the middle of the last tick, before some cars go on over small junctions, and a loaded city found those cars one street further. Now that is counted at the start of each tick. From each of 50 ticks, a city with 10,000 people saves the same after 60 more ticks, whether it was loaded or not. Before, it did not from 25 of them.

Power and water have to stay in the tick of a round: power stations wear by their load, which is not in saves.

## Orders of firms

Every 100 ticks, firms order goods, and the city looks for the cheapest supplier of each. It looked for ways from all that could be it, as far as the straight line told: 252 for 65 orders in one such tick, of which only 22 won. Now it looks back once from the customer, which tells how far it is from all of them, and looks for the way of the winner. The same suppliers win. This also happens in tick 12 now, not in tick 17, when homes leave as well. With 40,000 people these ticks took up to 640 ms and take up to about 160 now.

## Water that flows the same way

In each round, the city looked for the way of water from all plants to all buildings, and of sewage back. With 40,000 people, plants, buildings and streets were the same as in the round before in 18 of 19 rounds, and then it flows the same way. So the last way is remembered, and only looked for again when any of them changed. It is not saved: a loaded city looks once and finds the same.

Two more lists are made faster: which cells around a building are built on, for its temperature, and the homes near a firm that hires, which are sorted by distance only for the skill that it needs.

With 40,000 people, rounds took 140 to 170 ms and take 80 to 120 now, which is below the goal of 150. Ends of months take 20 to 90 ms less.

## Calls that nobody can answer yet

In each round, every call that waited asked every facility of its department whether one of all vehicles was free there. Often none is, and then nothing can change. Now it is found out once which facilities have a free vehicle, and calls of a department without any keep waiting without more work. With 40,000 people, rounds take 60 to 90 ms instead of 80 to 120, and ends of months 230 to 325 if no firms settle. The game does not change.

## Less at once when a month ends

Ends of months were the slowest ticks again. Some of what happened then can as well happen a little later:

- **People who leave because of stress, and changes of income** come 2 ticks after the end of a month. They count for the month that ended, as before.
- **New emergencies** break out in the third round after an end of a month instead of that round.
- **Places to park** are counted 2 ticks after a round.
- **Patients who come to clinics by themselves** came at each change of staff, and to know how many, the stress of the whole city was found out. That fell on ticks with many journeys or the land market. Now they come in ticks 22 and 46 of a month, as many as before.

With 40,000 people, ends of months take 165 to 215 ms instead of 230 to 350.

The shift of the firms, about 30 ms, could not leave alone: if it came 8 ticks earlier, people would still work at firms that close when books are settled. See [Firms are done before a month ends](#firms-are-done-before-a-month-ends).

## Work that was not needed

- **Ways by bicycle.** People do not cycle along arterials. If calm streets do not lead from one place to another, a search looked at all streets within reach before it gave up. Now it is known beforehand which junctions calm streets connect.
- **Other uses for empty buildings.** What could be built anew on the lot was drawn with all its setbacks, though only the area, the street front and the zone matter.
- **Homes that make way for others.** Prices of land and what is around each home were found out twice in the tick of the land market.

The game does not change. With 40,000 people, journeys take about 10 ms less in a tick, and about five of six ticks take no more than 150 ms.

## Land gets its value first

Every 250 ticks, land got owners and values, and then owners renovated, converted or gave up their buildings, all in one tick of 200 to 270 ms with 40,000 people. Now land gets its value at tick 182, and owners decide with it at 226. The first tick takes about 100 ms, and the other 134 to 150. Only the first market after a city was loaded takes longer, about 230 ms, as it has to find out again which lots go well together.

## Firms are done before a month ends

Shifts and settlements come together now, 8 ticks before a month ends. The city still gets taxes and pays subsidies at the end of that month. Ends of months take about 30 ms less, and 70 if firms settle.

## Not so far ahead

- **How far traffic is foreseen.** Whoever plans a way by car knew how full streets will be in the next 400 ticks. Few trips take that long. Now it is 200 ticks, and ticks with journeys take about 10% less. Outlooks of 200, 280 and 400 ticks were compared, one run each. With 200, after 1,000 ticks with 40,000 people, 19% of the ways to work were not made instead of 27%, and 28.5% of those who went to work drove instead of 25.7%. With 10,000 people after 3,000 ticks it was 17.5% instead of 20.4%, and 31.3% instead of 33.4%. One run is not enough to say that ways got better, but they did not get worse.
- **How people travel.** Who has a car and how much people shop was found out for all homes whenever a fiftieth of them left. Now it is found out for those who leave. That does not change the game, and ticks with journeys take another 10 to 15 ms less.

## Asked only when needed

- **Homes and the flu.** Every round listed all homes for the flu, also in summer and while nobody was ill. Now it does so only if someone is ill or immune, the flu arrives, or people get vaccinated. Newspapers ask who is ill only if someone is.
- **Residents** are counted once after owners fail and courts decide, not after each of the two.

That does not change the game. It saves about 5 ms at the end of a month and 2 in other rounds.

## What is left

The goal of the overhaul, no tick over 150 ms with 40,000 people, is not met. How near it is depends on the machine. The same build played the same 330 ticks from 1,451 on, on a machine that others use too:

| Runs                     | Mean          | Ticks over 150 ms |
| ------------------------ | ------------- | ----------------- |
| Three, one after another | 92 to 100 ms  | 2 to 5            |
| Six, up to an hour later | 107 to 159 ms | 8 to 206          |

So times of single runs say little here. To compare two builds, play them in turns, take the fastest of several runs for each tick, and look at systems that did not change as well.

In the first three runs:

- **Just after loading.** The first land market took 223 to 239 ms in all three runs, and the first tick more than 150 in two. They find out what a city that goes on knows already.
- **Ends of months** took 124 to 180 ms. All others over 150 were ends of months, one to three in each run, and not always the same ones.

The other goal, speed 4, needs 40 ticks a second. A city of 10,000 people can do that with about 19 ms for a tick. One of 40,000 plays 6 to 11 a second, and 10 would be normal speed. For more, several ticks of work must run at the same time, or people must travel less often.

Ticks run on [a thread of their own](PRF03_BACKGROUND_TICKS.md) where a browser allows it, so the page goes on drawing meanwhile.

The rest of this section is from before journeys were spread over more ticks. Journeys take most of a slow tick. They foresee where all cars go (0.3 s), let some look for better ways, and plan the trips of a tenth of all homes. Since then they do so in smaller parts, see [Smaller groups](#smaller-groups).
Where the time goes in a tick with journeys, in one run of 100 ticks with about 48,000 cars. Such a tick took about 1,000 ms:

| Part                             | Time   | Several threads                      |
| -------------------------------- | ------ | ------------------------------------ |
| Foresee where all cars go        | 255 ms | No: each car waits for others        |
| Look for better ways             | 250 ms | No: each choice changes the next one |
| Ways by car for new trips        | 100 ms | No: each choice changes the next one |
| Costs of streets before all that | 95 ms  | Partly                               |
| The rest of the trips            | 240 ms | Partly                               |

So several threads alone would leave about 600 ms, as long as cars do the same as now.

Another way is to spread the work of journeys over the ticks between them, with every car as it is. That was not tried. Two things stand in its way:

- A tick takes 220 to 247 ms on average in two runs of this city, journeys about 110 ms of it. So even work that is spread evenly is too much, and at least 30 to 40% of it has to go as well.
- What is foreseen in one tick and used in a later one has to be saved, or a loaded city would go on in another way.

Fewer cars in jams make this much easier; see above. Traffic as flows on streets instead of single cars would need less work, but it is another model of traffic and the owner's decision. The slowest ticks in these runs, at the end of a month, took about 1,400 ms.

With 10,000 people, usual ticks take up to about 170 ms, and those at the end of a month about 180 to 220 ms.

## Verification

- `cargo test -p prism-city --lib` covers the flow, firms that open one after another, and drivers who go around a jam.
- With only the change to senders, saves after 110 ticks of the city above were equal byte for byte.

## The nearest vehicle

When a call had to be answered, the city searched the streets from every facility that had a free vehicle, and then took the one that is there first. A larger city has more calls, more facilities and more streets, so this grew with all three. Most calls came at once when many vehicles were free, for example soon after a large city was made.

`dispatch.rs` now searches from the call outwards, and stops as soon as nobody farther away can be there first. It looks closely only at vehicles that arrive within 0.001 ticks of the first. If none of them can come back, it asks everyone, as before. A test compares both ways in 400 random street networks. Futures and saves do not change.

The slowest round of vehicles in new cities of `pace`, in ms, one run each on the same machine:

| Residents | Before | After |
| --------- | ------ | ----- |
| 40,933    | 2,104  | 49    |
| 102,497   | 52,791 | 286   |

## Zoning in a large city

Every change of a street or zone surveys all land, and compares it with the parcels that are there. To see whether each zoning district still has the same land, the city joined all of its parcels, one after another. Now it joins only those that differ: parcels never overlap, so what both surveys have in common makes no difference. Parcels, saves and futures do not change.

Another zone for one block of a new city with streets for 40,000 people took 1,135 to 1,371 ms, and takes 461 to 479 ms now (three times each, on the same machine). The rest is the survey of the whole city, spread over making the parcels, checking them and finding their outlines. Only a survey of the changed blocks would make it much faster.
