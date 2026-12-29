# Abandoned buildings

Owners used to repair every building as long as that paid off on paper, even if nobody had used it for years. Now some give up, and the building decays until somebody takes it over.

## What happens

- Once a year, an owner gives up a building that nobody used for two years, if its distress is 40 or more and there are more homes, shops or factories of that kind than anyone looks for.
- Nobody moves into an abandoned building, no firm opens there and nobody pays for its upkeep. It gets worse faster than an empty building with an owner.
- Its price falls by a fifth each year, for at most 15 years. Once homes or firms of that kind are in demand and the price is low enough for the work to pay off, somebody buys and renovates it. Then it is used again.
- It can also be turned into something else, be replaced, or be torn down by the city.
- Homes of the city and protected buildings are never abandoned.

## What players see and can do

- The inspector says that a building is abandoned, and the panel for inspections how many there are.
- Fewer empty zones, better services and lower taxes bring demand back. Tearing a building down frees the lot.

## Saves

Nothing new is saved. A building always had a `status`, and `abandoned` was one of its values, but no city ever had it. `vacancyDurationTicks` says how far the price fell. The save format stays 1.

## Levels of buildings

The plan asked for levels that buildings rise and fall by. The game already has what they stand for: owners renovate, developers replace homes by larger ones, and rents follow the condition. All of that now depends on the place, so there is no separate number for a level.

## Where it is

`engine/prism/city/src/city/abandonment.rs`, and `City::run_land_market` in `renewal.rs`.
