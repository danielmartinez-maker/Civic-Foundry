# Invariants and explanations (ANA-07)

## What changes for players

- **Why land costs what it does.** Click a parcel and open "Why the land is worth …" in the Inspector. It starts with what so much land usually costs, and says step by step what demand, the way there, services, the neighborhood, power and water, the street and sales nearby add or take off.
- **Where the money of a household goes.** Click a home and open the months of its households: wages, help, living costs, the home, and what is left or missing.
- **Cities that sold a vehicle open again.** A save could name a vehicle that was sold after its last call, and was then refused. It opens now.
- **Who worked in a building that is torn down looks for work at once.** Until now these people kept their job for up to a month.

The last two are errors that the checks below found.

### Why land costs what it does

`City::explain_land` in `engine/prism/city/src/city/renewal.rs` gives the parts, and the market gets its value from the same code. So the explanation cannot say something else than the price. The parts are added, and the sum, demand and sales nearby are multiplied, each within limits. The Inspector lists the neighborhood once, with what makes it better or worse.

### The month of a household

`City::household_month` in `engine/prism/city/src/city.rs` works out the next month of a household as `Households::settle_month` does, which uses the same type, `HouseholdMonth`.

## What must be so

`violations` in `engine/prism/city/src/invariants.rs` looks at a city between two ticks, and names what is wrong:

| Name              | What must be so                                                                        |
| ----------------- | -------------------------------------------------------------------------------------- |
| `BUILDINGS`       | What stands on a lot is what was built there last                                      |
| `PEOPLE`          | Everyone is counted once, and ages and groups add up                                   |
| `HOMES`, `ROOM`   | People live in homes that stand, and no home has more people than room                 |
| `HOUSEHOLD_MONEY` | What households have and owe is what their books say, and each amount has another side |
| `FIRM_MONEY`      | All accounts of firms add up to nothing                                                |
| `TREASURY`        | The cash book of the city adds up                                                      |
| `GOODS`           | Goods only appear and vanish when firms work, trade with the region or close           |
| `SHIPMENTS`       | Each truck carries what was ordered                                                    |
| `JOBS`, `WORKERS` | No firm has more workers than jobs, and nobody works at a firm that is gone            |
| `RIDERS`          | No vehicle has more riders than places                                                 |
| `FEATURES`        | Each feature is as its `can_be` allows                                                 |

`Checker` asks this after each tick, and remembers what it needs to compare two of them: goods, and mistakes in the cash book. Some old saves have a cash book that never added up, so only new mistakes count.

It runs in tests and never in the game:

- **Played cities.** Each city in `game/tests/played/futures.rs` is checked after every tick.
- **Random players.** `game/tests/played/properties.rs` plays 12 cities for 400 ticks. In a third of the ticks a player does something at random. Every 20 ticks the city is saved, opened and compared. `PRISM_SEEDS` plays others:

```bash
cd engine/prism && PRISM_SEEDS=0..1000 cargo test -p prism-game --test played no_player
```

A failure names the seed, the tick, the last edit and the invariant. The same seed always fails in the same way.

The plan asked for the checker in debug builds of the game, too. The page is only ever built for release, so nobody would have seen it there. The tests reach far more cities.

## Documents that tell the truth

`npm run policy:check` reads the documents about the game as it is now, such as [Architecture](ARCHITECTURE.md), [Simulation](SIMULATION.md) and the README. It fails if they name a type that no source has or a file that does not exist. Documents about older formats and single features may still name systems of the TypeScript game; see [the note](README.md#names-from-the-old-game).
