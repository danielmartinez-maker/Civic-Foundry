# Full streets, tunnels and lines that end

## What changes for players

- **Full streets hold others back.** Each street has room for only so many vehicles. Nobody can drive into a full one, so a jam grows backwards, from junction to junction.
- **Jams slow everyone.** The more vehicles are on a street, the slower they drive, but they never stand still for good: now and then one squeezes in.
- **Trucks wait their turn.** They stand in the same queues at junctions as cars.
- **Trams and BRT pass jams on wide streets.** They have lanes of their own on arterials and partly on collectors. On local streets they stand in the jam like a bus.
- **Metro lines need tunnels.** Stations alone do not make a metro. The Transit panel says between which stations tunnels are missing and what they cost: $400 for each cell, and [more in hard ground](SUB02_TUNNELS.md). **Dig tunnels** builds them, and trains leave right after.
- **Lines and stops can go.** **Delete line** in the Transit panel ends a line, and Bulldoze removes a stop. Undo brings them back.

## Rules

- Passengers of a line that is deleted get their fare back and look for another way from where they are. Who finds none walks.
- People in other vehicles who wanted to change to that line ride to where they would have changed, and go on from there another way.
- The city pays what the line cost since the last budget, and gets what it earned, when it is deleted.
- Lines pass a stop that is gone. If a line would have only one left, the stop stays: give the line other stops or delete it first.
- Tunnels stay when a line ends, and other lines can use them. If a station between two others goes, trains pass where it was.
- A line without all of its tunnels carries nobody, and nobody plans a journey with it.

## Saves

`transit.network.tunnels` is new and optional: pairs of metro stations, the one with the lower number first. It is absent without metro stations. In older saves it is absent although there may be metro lines, and then each of them has its tunnels. The format stays 2. Tunnels to unknown stations, to other stops, or twice between the same two, make a save invalid.

## Where it is

`engine/prism/city/src/congestion.rs` says how fast streets are, `junctions.rs` owns queues and who may enter a street, `economy/trucks.rs` queues trucks, and `transit/mod.rs` owns tunnels and lines. `city/transit.rs` pays for them.
