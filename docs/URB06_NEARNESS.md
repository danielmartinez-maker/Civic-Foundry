# How near jobs and people are

Homes are worth more near jobs, and shops and factories near people. Until now, all lots of the city were as easy to get to as each other: one number, how well people get around, counted everywhere. Two streets with the same houses, one beside the offices and one at the other end of the city, had the same land value and the same rents.

## What players see

- **Jobs nearby** in the housing layer and **People nearby** in the economy layer show how much of the city is near each lot.
- The inspector of a parcel says the same in numbers.
- Land in a center is worth more, rents there are higher, and it can be built up more densely. Families prefer homes near jobs.
- After a new street or a jam, that takes up to a month to change.

## Rules

- The map has blocks of 8 × 8 cells. For each block with a street, the game looks for the quickest ways on the streets as they are now. A job that takes no time to get to counts fully, one 120 ticks away counts half, and one 240 ticks away or more does not count.
- The sum is divided by all jobs of the city, so 40% means that the jobs nearby are worth 40% of all. The same goes for residents. Between the middles of blocks, the share changes evenly.
- A fifth of the blocks is measured in each round, all of them in a month. The first time, all are measured at once.
- A lot is as easy to get to as the whole city, plus the share here, minus the share where most people live (for jobs) or work (for people). So the average stays as it was, and small towns, where everything is near, change little.
- Where many jobs are near, a home is easy to get to however slow journeys elsewhere are: 500 of them make it 50%, and 2,000 make it 80%. For shops and factories, it takes twice as many people. So jams in one part of a large city no longer keep another from growing.
- That number is one part of the land value, the rent, how dense the city lets people build, and how much families like a home.

## What stays as it was

- How well people get around in the whole city is still measured by their journeys, on foot, by car and by transit. Nearness only counts streets.
- Whether a new firm opens still depends on the whole city.
- How easily freight gets to a lot was one number here. Now it is measured by place, and journeys count where they begin and end: see [How good journeys are, place by place](TRN08_ACCESS.md).

## Where it is

`Nearness` in `engine/prism/city/src/nearness.rs` owns the shares, and `City::way_there` in `city/src/city/nearness.rs` says what they mean for a lot. Saves have them in [`nearness`](SAVE_FORMAT.md#nearness).

With 10,000 people, measuring takes 17 ms at most in a round, about 2% of all ticks.
