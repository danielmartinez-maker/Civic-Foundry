# How fast the game is

```bash
cd engine/prism && cargo run --release -p prism-game --example pace
```

This builds a town, a city and a metropolis, each on a new map, puts a building on every lot, lets
2,000, 10,000 and 40,000 people move in, runs them for a while and times ticks, pictures, saving
and loading. A number at the end times only that many of the three. `pace -- grow 100000` builds and
times one city of that many people instead. Every tenth
tick is a round, and every fiftieth a month. They do more work than other ticks, and the player
waits for them.

Compare only runs on the same machine with nothing else running. The first line of each city says
how it ended. If a change was only meant to make the game faster, that line must stay the same, as
must the futures in `engine/prism/game/tests/futures.txt`.

## Results

Milliseconds, median and largest, as a native program on a shared four-core cloud machine on
2026-12-23. In a browser, the simulation takes longer.

| City | Tick | Round | Month | Picture | Saving | Loading |
| --- | --- | --- | --- | --- | --- | --- |
| 33 × 33 cells, 2,000 people | 0.88 / 9.20 | 5.12 / 5.72 | 39.44 / 46.64 | 2.57 / 3.98 | 19.65 | 35.49 |
| 81 × 81 cells, 10,000 people | 11.14 / 364.80 | 71.42 / 77.72 | 712.73 / 957.12 | 3.08 / 27.49 | 228.03 | 346.88 |

Before the work of that day, the same cities took 3.33, 29.83 and 89.32 ms, and 33.87, 2,148.43 and
3,622.09 ms for the median tick, round and month. A single tick in which developers bought land took
up to a minute in the larger one. The largest tick there is now one in which some of the drivers look
for a better way.

On 2026-12-28, on another machine of the same kind, before and after the first part of PRF-07. Milliseconds as above, and the median of the usual tick, which is neither a round nor a month. Before was measured once, and after twice:

| 81 × 81 cells, 10,000 people | Tick | Round | Month | 500 ticks |
| --- | --- | --- | --- | --- |
| Before | 6.08 / 238.40 | 56.50 / 65.47 | 658.51 / 746.62 | 14.85 s |
| After | 3.69 / 224.09 | 52.13 / 57.06 | 597.95 / 702.57 | 12.79 s |
| After, again | 3.40 / 217.97 | 50.01 / 58.75 | 621.78 / 699.32 | 12.51 s |

Each tick had looked up where every parked car stands, only to let a few leave, and had put the names of all open calls in order. `pace` now also lists how long each system takes. Of the 500 ticks after, drivers who look for a better way take about 32%, needs for services 14% and journeys 12%.

Two things were tried and left out:

- **Leaving out streets that are too far from the end on empty roads.** It did not help, because in full streets the limit of a search is far above that.
- **Fifteen small looks for better ways instead of three large ones.** The largest of these ticks fell from about 220 to 90 ms, but 500 ticks took 18.3 instead of about 13 s, as each look first has to foresee where all cars go. Ticks run on a thread of their own, so the time of all ticks matters more here.

Later that day, homes stopped sending out all travelers in the same tick. A tenth of them leave every ten ticks, together with the drivers who look for a better way, so that where all cars go is foreseen once for both. Two runs each, one after the other:

| 81 × 81 cells, 10,000 people | Tick | Round | Month | 500 ticks |
| --- | --- | --- | --- | --- |
| Before | 2.82 / 193.71 | 39.50 / 43.39 | 526.92 / 624.89 | 10.76 s |
| Before, again | 2.76 / 194.67 | 38.74 / 43.66 | 534.99 / 613.96 | 10.76 s |
| After | 3.07 / 143.85 | 38.91 / 44.36 | 338.97 / 376.77 | 12.23 s |
| After, again | 2.88 / 143.90 | 39.21 / 43.70 | 341.04 / 373.85 | 12.14 s |

The long ticks are shorter, but all together take 13% longer, as where cars go is foreseen 11 times in 100 ticks and not 6 times. What is left of a month is mostly the economy, with about 105 ms every other month, and a dozen systems with 15 to 30 ms each.

Then the work of a month was spread over several ticks, and less of it done twice:

- Births and deaths, long illness and attendance at schools come 20 ticks before the end of a month. That is the tick of a round, as only rounds measure what they read.
- Firms order supplies and send trucks 20 ticks after a shift ends, and not in the same tick.
- Guests of hotels, and people who go to events, set off without a forecast of all traffic. Their cars look for a better way soon afterwards.
- How stressed people are is found once for illness and attendance, and what a home costs once for all who live there.

Two runs each, in turns, on a slower machine than above:

| 81 × 81 cells, 10,000 people | Tick | Month | 500 ticks |
| --- | --- | --- | --- |
| Before PRF-07 | 6.29 / 241.66 | 639.00 / 740.94 | 15.09 s |
| Before PRF-07, again | 6.46 / 238.87 | 656.16 / 749.93 | 15.17 s |
| Homes in groups | 4.31 / 177.06 | 413.80 / 446.49 | 15.37 s |
| Homes in groups, again | 4.12 / 173.29 | 406.58 / 444.00 | 15.02 s |
| Months spread | 4.47 / 176.27 | 176.95 / 204.69 | 14.84 s |
| Months spread, again | 4.07 / 168.59 | 169.35 / 192.26 | 14.20 s |

Two more systems were tried in the middle of a month and put back. Saves in which people left because of stress in another tick than the last of a month are refused, and incomes read what is only settled then, so a loaded city went on differently.

`game/tests/pace.rs` [now fails](PERFORMANCE_BUDGETS.md) when ticks become much slower.

Then large cities got their turn. Four things took most of the time there:

- **Ways across the city.** Whoever plans a way no longer weighs every street in between: the longer they look, the more they prefer streets that lead on to the end. Compared with the best way, that made ways 1.5% longer with 10,000 people and 6% with 40,000.
- **Better ways.** Drivers who are held up look for a way around the next 40 streets and then go on as before, unless a street further on is closed.
- **Where cars go.** The planner knew how full streets will be for the next 400 ticks, but followed every car to its end and put it in the queue of each junction. Now it stops there too. (Since December 31 it is 200 ticks, see [Grown cities](PRF03_GROWN_CITIES.md#not-so-far-ahead).)
- **How well services reach homes.** There was a search through the whole city from each door of each service. Now there is one for each service, and it ends where that is of no use.

Two runs each, in turns:

| 81 × 81 cells, 10,000 people | Tick | Round | Month | 500 ticks |
| --- | --- | --- | --- | --- |
| Months spread | 4.90 / 186.90 | 54.84 / 133.14 | 183.69 / 204.42 | 15.49 s |
| Months spread, again | 4.99 / 194.30 | 56.87 / 146.54 | 198.46 / 214.57 | 15.99 s |
| Large cities | 5.25 / 128.94 | 40.31 / 118.58 | 170.91 / 201.00 | 11.84 s |
| Large cities, again | 6.73 / 136.05 | 45.84 / 127.07 | 200.21 / 224.81 | 14.43 s |

The metropolis was played once each. Two other programs ran during the first, so the difference is a bit smaller than it looks:

| 161 × 161 cells, 39,000 people | Tick | Round | Month | 500 ticks |
| --- | --- | --- | --- | --- |
| Months spread | 27.61 / 5,426.14 | 743.57 / 1,131.26 | 1,497.13 / 8,520.45 | 259.36 s |
| Large cities | 28.10 / 956.01 | 280.55 / 637.43 | 1,042.99 / 7,905.43 | 87.34 s |

The city of 10,000 has 8,368 instead of 8,370 people after 2,000 ticks, and people take about as long to work.

A metropolis is still slow, with 5.7 ticks a second. The month of 7.9 s happens once: 4,428 firms open in the same tick, as the city was built all at once, and after each of them the labor market is worked out again. Of the rest, 44% is journeys.

On 2026-12-29, before and after [residents became persons](PER05_PEOPLE.md). This was measured without the faster search for ways in large cities above. Two runs each, in turns. More people came to the larger city, so its ticks have more to do:

| 81 × 81 cells | Residents | Tick | Round | Month | 500 ticks | Saving | Loading |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Groups | 9,597 | 3.81 / 165.36 | 48.90 / 111.72 | 167.01 / 188.16 | 13.76 s | 202.29, 41.9 MB | 291.98 |
| Groups, again | 9,597 | 3.91 / 165.29 | 49.84 / 112.68 | 167.79 / 187.32 | 13.91 s | 211.81, 41.9 MB | 301.25 |
| Persons | 11,497 | 3.87 / 157.69 | 48.16 / 75.88 | 112.75 / 146.47 | 12.74 s | 185.80, 36.0 MB | 275.71 |
| Persons, again | 11,497 | 3.53 / 156.05 | 47.28 / 78.23 | 107.80 / 138.78 | 12.19 s | 181.00, 36.0 MB | 263.94 |

In the town of 33 × 33 cells, 500 ticks fell from 0.89 to 0.69 s, and a month from 18.9 to 10.7 ms. What helped:

- Households stand in one list in the order of their numbers. Who lives where is counted once after a change, and everything that asks reads that. Copies of a city share the list until one of them changes it.
- Money can change without a new count.
- What happens by chance is worked out from a few numbers, without texts or a stream of random numbers.
- People who live alone find a partner by looking up an age in a sorted list, and not by comparing everyone.

The people alone, without a city, in milliseconds:

| People | A month of life | A month of money | Counting who lives where | Finding who works | Saving |
| --- | --- | --- | --- | --- | --- |
| 10,000 | 1.1 | 0.1 | 1.5 | 0.1 | 3.0, 0.9 MB |
| 100,000 | 11.7 | 1.3 | 11.6 | 1.1 | 19.2, 8.8 MB |
| 250,000 | 33.5 | 3.3 | 45.0 | 3.2 | 61.3, 22.3 MB |

So 100,000 people fit in a tick. A whole city of that size does not yet, because of its traffic, as the metropolis above shows.

The metropolis was played once each, with persons and the faster search for ways. When firms open, who has no work is now counted once and then followed, where it was worked out again from everyone for each firm:

| 161 × 161 cells, 45,868 people | Tick | Round | Month | 500 ticks | Saving | Loading |
| --- | --- | --- | --- | --- | --- | --- |
| Worked out for each firm | 25.14 / 966.62 | 254.34 / 426.11 | 716.87 / 16,066.70 | 84.84 s | 1,144.92, 187.9 MB | 1,663.66 |
| Followed | 24.66 / 993.46 | 266.71 / 455.22 | 754.61 / 1,820.55 | 70.72 s | 1,149.66, 187.9 MB | 1,713.33 |

So the month in which 4,428 firms open takes 1.8 s instead of the 7.9 s above, with about 18% more people. All three cities ended the same with both.

Older results were for cities without people, so they cannot be compared.

### Up to 400,000 people

On 2026-12-31, new cities of `pace -- grow`, one run each, with the [faster way to the nearest vehicle](PRF03_GROWN_CITIES.md#the-nearest-vehicle). Milliseconds, median and largest of 100 ticks. The memory is the most that the program ever used, also to save and to load the city again:

| People | Map | Copy | Tick | Round | Month | Save | Memory |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 40,933 | 161 × 161 | 5 / 11 | 73 / 112 | 49 / 88 | 120 | 77 MB | 0.4 GB |
| 102,497 | 257 × 257 | 27 / 34 | 336 / 669 | 154 / 398 | 402 | 198 MB | 1.1 GB |
| 204,914 | 361 × 361 | 65 / 83 | 1,020 / 2,995 | 381 / 1,223 | 949 | 395 MB | 2.3 GB |
| 409,843 | 509 × 509 | 133 / 186 | 3,648 / 16,434 | 952 / 4,179 | 3,419 | 789 MB | 4.5 GB |

The game holds together with 400,000 people, but it is far too slow to play. These cities are new: grown ones have more calls, deals and history, and take longer to copy. A program in a browser can use no more than 4 GB, so saving and loading the largest would need less memory there.

Two systems take most of the time in the largest city, and both grow faster than the city:

| All 100 ticks, in seconds | 40,933 people | 409,843 people | Times |
| --- | --- | --- | --- |
| Journeys and better ways | 3.1 | 194.0 | 63 |
| Reach of services | 1.0 | 134.3 | 138 |
| Everything else | 3.0 | 60.4 | 20 |

### Copies that share what did not change

On 2026-12-31, two grown cities before and after KRN-11. The background worker copies the city, runs a tick on the copy and drops the old one. Milliseconds, the faster of two runs for each tick, twice in turns:

| City | Ticks | All | Median | Largest | Over 150 ms |
| --- | --- | --- | --- | --- | --- |
| 10,000 people, before | 210 | 3,712 / 3,566 | 16.9 / 16.6 | 62 / 63 | 0 / 0 |
| 10,000 people, after | 210 | 3,086 / 3,139 | 14.3 / 14.3 | 58 / 60 | 0 / 0 |
| 40,000 people, before | 110 | 13,915 / 13,849 | 128 / 128 | 270 / 266 | 22 / 23 |
| 40,000 people, after | 110 | 11,857 / 11,651 | 113 / 110 | 259 / 250 | 6 / 5 |

### Counts by building that are kept

On 2026-12-31, before and after KRN-12, with a copy of the city for each tick. Milliseconds for 100 ticks of a grown city of 40,000 people and 200 of one of 10,000, the fastest of seven runs for each system and tick, twice in turns:

| | 40,000 before | 40,000 after | 10,000 before | 10,000 after |
| --- | --- | --- | --- | --- |
| All | 9,111 / 9,383 | 9,024 / 9,219 | 2,506 / 2,522 | 2,491 / 2,562 |
| Reach of services | 955 / 972 | 870 / 894 | | |
| Economy | 315 / 324 | 271 / 276 | | |
| Developers | 486 / 495 | 447 / 457 | | |
| Needs for services | 143 / 147 | 111 / 114 | | |
| Copy, and dropping the old city | 1,465 / 1,516 | 1,607 / 1,638 | | |

### Finding buildings and firms

On 2026-12-31, before and after KRN-13. Drawing a map of the city in the page, once, in ms:

| Map | 10,000 before | 10,000 after | 40,000 before | 40,000 after |
| --- | --- | --- | --- | --- |
| Earthquakes | 82 | 5 | 1,672 | 27 to 29 |
| Condition | 79 | 1.4 | 1,621 | 6 |

100 ticks with 40,000 people, with a copy of the city for each, took 9,122 ms before and 8,977 after; 200 ticks with 10,000 took 2,745 and 2,617. That is the fastest of six runs for each system and tick.

### What a tick pays for its copy

On 2026-12-31, before and after KRN-14, in ms:

| | 10,000 before | 10,000 after | 40,000 before | 40,000 after |
| --- | --- | --- | --- | --- |
| Copy and drop, nothing changed | 0.88 | 0.10 | 4.8 to 8.3 | 0.61 |
| Copy in a tick | 2.2 | 0.4 | 11.2 | 2.3 |
| Drop of the old city in a tick | 1.1 | 0.5 | 5.3 | 2.2 |
| A tick with both | 15.3 | 13.1 | 98.8 | 90.3 |

The last three are the means of 60 ticks (200 with 10,000 people), of which each is the fastest of five runs.

### Work on several cores

On 2026-12-31, before and after KRN-15, on a machine with four processors. A copy of the city, a tick on it, and dropping the old one, in ms, for 110 ticks of a grown city of 40,000 people. For each system and tick the fastest of four runs:

| | Before | 1 worker | 2 workers | 4 workers |
| --- | --- | --- | --- | --- |
| All | 10,414 | 8,946 | 8,271 | 7,515 |
| Slowest tick | 246 | 246 | 208 | 148 |
| Ticks over 150 ms | 3 | 2 | 2 | 0 |
| Journeys and better ways | 4,232 | 2,685 | 2,640 | 2,553 |
| Reach of services | 1,144 | 1,208 | 888 | 616 |
| Nearness | 364 | 356 | 251 | 124 |

So most of the gain needs no second core: searches for ways no longer clear lists as long as the city. In single runs, ticks still go over 150 ms. With 10,000 people, 200 ticks took 2,849 ms before, 2,650 with one worker and 2,580 with four.

In a browser on the same machine, which also draws the page, 110 ticks took 10.5 to 13.3 s without helpers (median 11.5) and 9.6 to 11.6 s with two (median 11.0), in five runs each. More processors were not measured.

### Who a service reaches

On 2026-12-31, before and after the first part of SIM-06. Each facility used to note how far every junction of the city is, and then every building every facility. Now a facility only notes the buildings that it reaches, and schools are looked for farther out only while someone still needs a seat. "Reach of services" in 60 ticks, in ms, one run each, without helpers, from a build without link-time optimization:

| People at the end | Before | After |
| --- | --- | --- |
| 10,155 | 87 | 106 |
| 47,929 | 1,049 | 860 |
| 101,885 | 5,092 | 2,903 |

All three cities were the same to the last bit at the end. In the smallest, the difference is within what other systems varied between the two runs.

### Drivers who know flows

On 2026-12-31, before and after SIM-02 and the part of SIM-06 above. "Journeys and better ways" in 60 ticks, in ms, one run each, without helpers, from a build without link-time optimization:

| People at the start | Before | After |
| --- | --- | --- |
| About 10,000 | 1,286 | 1,194 |
| About 48,000 | 10,050 | 4,208 |
| About 102,000 | 7,603 | 3,861 |

The city of 102,000 is new and has fewer cars on its streets than the grown one of 48,000. Small cities do not use flows, so their difference is chance.

What it does to grown cities, as means after the first third of 1,800 ticks (10,000 people) and 600 ticks (48,000), one run each. The smaller city was made to use flows for this:

| | 10,000: cars | flows | 48,000: cars | flows |
| --- | --- | --- | --- | --- |
| Trips not made | 29.6% | 31.3% | 33.4% | 32.4% |
| By car | 19.3% | 21.3% | 16.5% | 18.6% |
| On foot or by bicycle | 51.1% | 47.4% | 50.1% | 49.0% |
| Median commute, ticks | 432 | 448 | 532 | 496 |
| People without work | 4,031 | 4,014 | 15,822 | 16,265 |

The design's limits are 5 points for the first three, 15% for the commute and 5% for people with a job, of which those without work are a sign.

### Work for each car and each search

On 2026-12-31, before and after the second part of SIM-06, both with the two parts above. A city of about 405,000 people with 58,000 cars on the way, 50 ticks, four threads of a machine with four processors, one run each, from a build without link-time optimization. In ms:

| | Before | After |
| --- | --- | --- |
| Median tick | 1,055 | 510 |
| Mean tick | 1,088 | 747 |
| Slowest tick | 4,012 | 3,640 |

So such a city is not playable yet: the target is 150 ms for every tick. The slowest ticks are those in which services are measured, developers build and people move. A search for a car's way takes 0.11 ms on average there.

In a city of 48,000, where each home used to look at every shop, travel stays as it was: trips not made 39.9% (39.5% before), by car 16.0% (16.4%), on foot or by bicycle 44.1% (44.2%), median commute 503 ticks (488), and 16,559 people without work (16,167). These are means of the last two thirds of 240 ticks, one run each. Cities below 30,000 people develop as before, to the last bit.

### All ticks of a large city

On 2027-01-01, for SIM-06. A grown city of 425,000 people with firms, 50 ticks, four threads of a shared machine with four processors, two runs each, from a build without link-time optimization. In ms:

| | Before | After |
| --- | --- | --- |
| Median tick | 778 and 815 | 467 and 460 |
| Mean tick | 984 and 1,028 | 655 and 659 |
| Slowest tick after the first | – | 1,361 and 1,312 |
| First tick after loading | 5,123 and 5,052 | 4,370 and 4,455 |

What some systems took in their slowest tick, one run each:

| | Before | After |
| --- | --- | --- |
| Firms look for suppliers | 3,013 | 949 |
| Calls find vehicles | 1,014 | 448 |
| Developers build | 721 | 330 |
| People move | 993 | 714 |
| Reach of services is measured | 1,013 | 817 |

The city is the same after 50 ticks. No tick is below the goal of 150 ms yet. At normal speed, ten ticks should pass in a second, and about 1.5 do. An ordinary tick sends off journeys (about 230 ms, in every second tick), and moves cars (55), service vehicles (45) and streets (45) on.

The program takes up to 3.2 GB for this, as before, and the save has 880 MB. A browser allows 4 GB, so a city cannot become much larger there.

The work of rounds and months was not spread over more ticks. Ticks run beside the page, so a long one does not hold up a frame, and to spread them would add work to all: each group of travelers that sets off needs its own view of the traffic, for example. What counts is how long all ticks take together.

### Areas that are watched closely

On 2026-12-31, for SIM-01. The city of 405,000 people from above with 113,920 junctions, 24 ticks, four threads, one run each. The watched junctions are those around the busiest street:

| Watched junctions | None | 1,000 | 4,000 |
| --- | --- | --- | --- |
| Median tick, ms | 596 | 604 | 579 |
| Mean tick, ms | 765 | 767 | 759 |

The differences are chance. So 4,000 junctions can be watched. More were not measured.

## Who gets which job

Until now, healthy firms chose one after another, each the workers nearest to it, and took them from firms next door. With [SIM-05](superpowers/plans/2026-12-31-multi-resolution-simulation.md), those who are nearest to each other come together first. Means of the last two thirds of each run, in grown cities:

| City | Ticks | Median commute, before → after | Without work | Trips not made | On foot or by bicycle |
| --- | --- | --- | --- | --- | --- |
| 11,300 people | 900 | 321 → 184 ticks | 4,054 → 2,932 | 35 → 22 % | 48 → 65 % |
| The same | 6,000 | 486 → 299 ticks | 3,623 → 3,212 | 26 → 20 % | 52 → 60 % |
| 47,900 people | 240 | 503 → 459 ticks | 16,559 → 15,378 | 40 → 34 % | 44 → 49 % |
| 47,700 people | 240 | 460 → 408 ticks | 18,667 → 16,761 | 45 → 40 % | 39 → 45 % |

This is meant to change how cities develop, so the limits for traffic flows do not apply. After 6,000 ticks, the small city has 12,250 people instead of 11,600 on average, and 627 open firms instead of 383.

A new city of 400,000 people opens all of its 44,645 firms in one tick. Each founder asked who would still be without work, which matched the whole city again. Now only what a new firm changes is matched. Founders also counted all firms, and firms looked at all others for their clusters; both are faster with the same results.

| The slowest tick when 44,645 firms open, 4 threads | |
| --- | --- |
| Before | 658 s |
| After | 6.5 s |

Earlier measurements of this city ended before that tick and did not show it.

## Firms of a huge new city

PRF-03 makes that tick shorter still. 4 threads of a small server. The last row is the least of 15 runs of the same tick, and the others are single runs.

| Tick 242 of a new city of 400,000 people | All | Economy |
| --- | --- | --- |
| Before | 7.9 s | 7.6 s |
| The same city, faster | 1.6 s | 1.4 s |
| And firms open in groups | 0.20 s | 0.05 s |

- Firms and workers find each other on several threads. When many firms are new, everybody is matched again at once instead of after each firm.
- Parking is surveyed in parts, in the order of the buildings, and how many places are taken is known already.
- If more than 2,500 firms are founded at once, 2,500 of them are asked every 4 ticks whether they open, the first ones 4 ticks later. Only huge cities that are new have that many, and they develop differently. In all others nothing changes.

The jobs of the huge city fill later:

| Ticks after firms were founded | Open firms, all at once → in groups | Filled jobs |
| --- | --- | --- |
| 59 | 44,645 → 35,000 | 66,976 → 45,691 |
| 109 | 44,645 → 44,645 | 89,788 → 79,677 |

Ticks in which a group opens take about 0.1 s longer. Most other ticks of this city still take more than 0.5 s, mainly for journeys, the reach of services and developers.
