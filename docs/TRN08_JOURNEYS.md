# Journeys to real places

People used to set off for any workplace and any shop, picked by turns. Now they go to where they work, learn and like to shop.

## What changes for players

- **Workers go to their own workplace.** A home far from jobs means long journeys for the people in it, and a large employer fills the streets around it.
- **Pupils go to the school that has a seat for them.** A new school shortens their way.
- **Shops near home and large shops get more customers.** Shopping streets far from homes get few.
- **People do not all choose alike.** If two ways of travel are about as good, some take each. Lower fares, dearer parking or tolls move some people, not everyone at once.
- **Each car needs a parking place.** A trip that stands for ten drivers takes ten places, not one. Those who find none walk, cycle, ride or stay at home.
- **Nobody is in two places.** Those who still wait at a junction do not leave home again.

## Rules

- People who go from one home to one place leave together. If the workers of a building have more than a few workplaces, up to four trips stand for all of them, one for each ten people. Others stand for them in the next round, and in the long run as many go to each place as work there.
- The city does not say which of its offices somebody works in, but each person always goes to the same one.
- People like a shop by its size, and half as much for each 8 cells farther away.
- A way that costs 12 ticks more than the best is taken by about a third as many people. If fewer than one in twenty would take it, nobody does.
- If more want to drive than can park, as many drive as there are places, and the others choose again.
- Commuters leave their parking place after 60 ticks and shoppers after 25, so that it is free when they come the next time, 100 ticks later.
- Trips to school count as trips to work in reports.

## Saves

`parking.reservations[].spaces` is new and optional: how many places a trip takes. It is absent if it is one, which is what older saves mean. The format stays 2. Zero places, or more than there are, make a save invalid. Cars of one trip that park in several places have a reservation for each, whose names end in `+1`, `+2` and so on.

## What is not there yet

Reports have one number for how good journeys are in the whole city. What it is at each place is in [How good journeys are, place by place](TRN08_ACCESS.md).

See also [Full streets, tunnels and lines that end](TRN08_STREETS.md).

## Where it is

`engine/prism/city/src/city/travel.rs` finds who leaves and where to, `travel/mod.rs` bundles them and lets them choose, and `parking.rs` owns the places.
