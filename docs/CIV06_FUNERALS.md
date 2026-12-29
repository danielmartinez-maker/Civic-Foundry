# Cemeteries and hearses

## What changes for players

- **Cemetery** ($18,000, $150 a month, key `]`): two hearses and 600 graves. When all are taken, it can do no more.
- **Crematorium** ($48,000, $420 a month, key `\`): four hearses, and it never fills up.
- Undertakers of other towns fetch three people a month, so towns of a few thousand people need neither.
- Those who died and whom nobody fetches wait where they lived. That makes the people who still live there ill. News tells of it, the Housing panel counts them, and the Inspector shows where they are.

## Rules

- Funerals are held each month, right after births and deaths. Who died first is fetched first, by the nearest place that has hearses and graves left.
- A hearse has 600 units of work a month. A funeral takes 20, and 2 more for each tick of the way. So a cemetery near homes does more, and full streets make it do less. A way of more than 240 ticks is too long.
- A city that does not pay all its bills has as much less work from its hearses.
- Those who died without a home are taken in by other towns, besides the three.
- Everybody who died has had a funeral or still waits; nobody is lost.
- Three or more who wait in one building lower the health that its residents aim for by 8 points of 100.

Hearses are not cars on the map: only the length of their ways counts. Tearing down a cemetery gives no money back, and its graves are gone.

## Saves

`funerals` has the places with their graves, who waits and since when, and how many were taken to other towns. It is optional and absent if there is nothing to tell. The format stays 2. Loading refuses more graves than there can be, places where none can stand, and deaths in the future.

## Where it is

`Funerals` in `engine/prism/city/src/funerals.rs` owns the state, `City::hold_funerals` in `city/src/city/funerals.rs` finds the ways, and `Households::live_month` tells who died where. Both kinds look like a library, as they have no pictures of their own yet.
