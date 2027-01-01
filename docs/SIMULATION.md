# Simulation

How the parts of a city work on each other. [Architecture](ARCHITECTURE.md) says which module owns what, and the document of each feature has its numbers. Paths start in `engine/prism/`.

## Deterministic execution

`City::step` in `city/src/city/tick.rs` lets one tick pass. It goes through the table `City::SYSTEMS` from top to bottom. Each system has a name and runs at one of these times:

| When         | Every                                  | What                                                                                                              |
| ------------ | -------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| `Tick`       | tick                                   | Streets, services, calls and crews, firms, journeys, traffic, building sites                                      |
| `Round`      | 10 ticks                               | Power, water and sewage, waste, emergencies and crews, breakdowns, damage and repairs                             |
| `Month`      | 50 ticks                               | Budget, property, money of households, courts, elections and all that people ask of the city                      |
| `EarlyMonth` | 50 ticks, first at 16                  | Wear of buildings, goals                                                                                          |
| `NewMonth`   | 50 ticks, 2 after the end of a month   | People leave because of stress, and incomes change. Both count for the month that ended                           |
| `AfterMonth` | 50 ticks, 6 after the end of a month   | Homes get their prices, and people come and move, as many as the end of the month found out that want to          |
| `MidMonth`   | 50 ticks, 14 before the end of a month | Births and deaths, long illness, attendance at schools. They have a tick of their own so that none takes too long |
| `MidRound`   | 10 ticks, first at 4                   | What is near each place, developers, visitors and renovations                                                     |
| `LateRound`  | 10 ticks, first at 8                   | How well services reach each building                                                                             |
| `LandValues` | 250 ticks, first at 182                | Homes get their prices, and land gets owners and values                                                           |
| `LandMarket` | 250 ticks, first at 226                | Renovation, other uses, replacing and abandoning buildings                                                        |

Some systems of `Tick` do more in some ticks. Firms make and sell goods 8 ticks before a month ends, and settle their books then in every fifth month. New emergencies break out every 100 ticks, first at 30. Patients come to clinics by themselves at 22 and 46 of each month. Parking places are counted every 20 ticks, first at 2.

A year has 12 months, or 600 ticks.

Most systems read what others wrote in the same tick, so another order is another game. `game/tests/futures.txt` fails if it changes. `cargo run --release -p prism-game --example pace` shows how long each system takes, and `game/tests/pace.rs` fails if ticks [take much longer](PERFORMANCE_BUDGETS.md).

Between two ticks, players change the city only through the edits in `city/src/city/edits.rs`, which are noted in a journal. The same city with the same edits at the same ticks always has the same future, also on another machine. See [Recordings](KRN06_RECORDINGS.md) and [ADR 0009](adr/0009-journal-and-systems.md).

## What drives a city

```text
jobs, homes and how good life is  → people come and go
people                            → workers, customers, pupils, patients, journeys
workers and customers             → firms open, pay, grow or close
firms and people                  → traffic, need for services, power and water, waste
streets, services and supplies    → what each place is like
what a place is like              → prices of land and homes
prices                            → what developers build, and who lives there
all of it                         → taxes and bills, and what people think of the mayor
```

Nearly all of this goes by place. A home has the clinic, the power and the journey to work that it gets itself, and not an average of the city.

### From land to a building

1. **Parcels.** Zoned cells beside a road become parcels, in `domain/src/cadastre/`. A new survey keeps the parcels that did not change.
2. **What may be built.** `zoning_rules.rs` turns the rules of a zone into an envelope: setbacks, coverage, height and floor area.
3. **What would fit.** `massing.rs` tries building types in that envelope at several sizes.
4. **What it is worth.** `projects.rs` compares costs and rents. Prices come from `land_prices.rs`: the usual price, times the market, the place and what is near.
5. **Who builds.** `developers.rs` lets developers compete with the money that they have. `property/` finds a lender and a contractor, and sees to permits, hearings and the people who have to move.
6. **Its life.** `wear.rs` ages the building. Once in 250 ticks, `best_use.rs` weighs whether to keep, renovate, convert or replace it. A building that nobody wants for years is given up.

### A month of a household

Wages come from the jobs that its members have, and help may come from the city. Living costs, the home and water go out. What is left is saved. If savings run out, debts grow, and in the end the household may move, be evicted or leave. Each amount is posted in `household_books.rs` with who got it. The Inspector shows the month of each household in a building.

Who works where is found at each shift of 50 ticks, by skill and by how long the way is. People keep their job as long as the firm has it. If the building is torn down, they lose it at once.

### Who gets what

Jobs, seats at school and what services can do are matched in one way, in `city/src/matching.rs`: of all pairs that are still possible, the one that costs the least comes first. So nobody gets more than there is, and no two could change with each other so that both are better off. For services and schools, the cost is the time on the way. For jobs, it is the distance in cells plus up to 20 for a firm that is about to close, and people first take what fits their skills. Nobody loses a job to somebody who lives nearer.

Homes go by need instead: those who lost theirs choose first, then those who have waited longest, and each takes the best that is left. The city panel says under "Who finds nothing" how many look in vain, and why.

### A day of traffic

Every second tick, a fiftieth of the homes sends out trips, so that each home does once in 100 ticks, to the job, the school or the shops that these people really have. They choose between walking, cycling, public transport and driving by time and money. Drivers count the wait at junctions too. Nobody leaves if a commute would take 720 ticks or more, or shopping 405. Cars wait at junctions, queue where the next street is full, and need a place to park. How journeys went decides what a place is worth. See [Journeys](TRN08_JOURNEYS.md).

### Services

Buildings have needs, and facilities have staff, vehicles and room. `coverage.rs` shares out what facilities can do, the nearest first, until they are full. Fires, crimes and patients come by chance, more often where the risk is higher, and vehicles drive there on the streets. See [Services that run out](CIV06_SHARED_CAPACITY.md).

### Supplies

Power flows along the streets from the stations, and lines and pipes carry only so much. Services and homes come before shops and factories. Water is counted in whole units, and what comes back is treated or makes the ground dirty. See [Power lines](UTL11_POWER_LINES.md) and [Pipes](UTL11_PIPES.md).

## What adds up

Money, goods, water, waste and people come from somewhere and go somewhere. Tests check that after each tick; see [Invariants](ANA07_INVARIANTS.md).

## Profits of firms

Firms settle their books every 250 ticks, first at 242, and work every 50, first at 42. Their profit is what they sold, less the goods that are gone, wages, rent, utilities, water, freight, taxes and interest.

- **Goods in stock are no loss.** A firm that opens fills its store first, often on credit. That costs money, but the goods are still there. They become a cost once they are sold, used up or gone bad. Work adds no value to goods until they are sold.
- **Shops ask 75% more than they pay.** From that they pay wages, rent and taxes. Usual prices are $8 for industrial inputs, $16 for manufactured goods and $24 for consumer goods. They rise and fall with what firms have in stock, see [Prices, wages and the money of households](ECO08_PRICES.md).

A firm of any kind with all workers, good services and enough goods earns more than it spends, before freight. For factories and warehouses little is left, so those with vacancies, poor services or long ways still lose money and close in the end. Shops can stand more.
