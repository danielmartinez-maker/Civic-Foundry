# Noise, neighbors and sales nearby

Land has a price of its own at each place. It already depended on jobs, people, services, supplies, parks, clean air and the name of the district. Three more things that people see or hear count now.

## What changes for players

- **Street noise.** Homes beside loud streets are worth less and bring less rent. Shops and factories do not mind.
- **Abandoned buildings.** They pull down everything within four cells, and buildings nearby wear faster. Three next door are as bad as can be. Tearing them down helps at once.
- **What people paid.** Where homes sold for more than they should have cost, land for homes gets dearer, and where they sold for less, cheaper. Rents do not follow sales.

The inspector of a parcel shows what homes nearby sold for, and how run-down the neighborhood is.

## Rules

- Noise below 30 of 100 disturbs nobody. The loudest takes 0.2 from the quality of a neighborhood, and the worst neglect takes 0.4.
- The last 48 sales of homes count, up to 16 cells away, and nearer ones more. Two sales next door decide half of the price, and more sales a larger part. They change the value of land by 0.8 to 1.25 times.
- Sales are compared with what a home should cost at its rent. As rents do not follow the value of land, prices cannot chase themselves.

## Saves

Nothing new is saved. Noise follows from traffic, and saves had the sales of homes already.

## Not yet

Dirt in the ground and in water stays for later: pipes and sewage become networks in Phase 8, and that is where it would come from.

## Where it is

`engine/prism/city/src/city/surroundings.rs`, and `LotConditions` in `land_prices.rs`.
