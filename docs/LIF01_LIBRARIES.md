# Public libraries

A city can have any number of libraries. Pick the Library tool (V) and build one on a free cell beside a road for $35,000. The preview says how many people would come now. Click a library with Inspect to see its visitors and to choose how long it is open.

| Hours | Open a day | Room for | Staff | Cost each month |
| ----- | ---------: | -------: | ----: | --------------: |
| Short |    4 hours |       30 |     2 |            $200 |
| Usual |    8 hours |       60 |     4 |            $350 |
| Long  |   12 hours |       90 |     6 |            $500 |

The room is for each time that people travel, which is every 100 ticks or two months. A new library has the usual hours.

**Who uses it.** Residents go to the library that is nearest along open streets, up to 30 road cells or 600 m away. If two are as far, all go to the one in the cell with the lower number. Each time, 15% of the residents want to come. If that is more than there is room for, all homes send fewer by the same share.

**How they get there.** Like those who go to [a festival](TOU03_FESTIVALS.md) or [the college](EDU02_COLLEGE.md): on foot, by bicycle, transit or car, whatever costs them the least time and money, together with everyone else. Those who find no way that is worth it stay at home. Reports about how residents travel leave these trips out.

**What it is worth.** The share of those who wanted to come that did, times the share of its bills that the city pays. With a full share, a library adds 12 points of 100 to the quality of the neighborhoods that use it. Shops and factories get nothing from it. People pay more for homes in a better neighborhood, and builders like to build there. A new library is worth nothing until its first visitors came.

**Staff.** Those who work there are residents, as in other public buildings, so they are missing elsewhere.

**What players see.** The Inspector shows the hours, how many wanted to come and did, the cost and how far homes can be, and says so if it is too full or the city does not pay all its bills. The form shows how many would come now, and the room and cost of each choice. A home shows whether a library is nearby and what it is worth now. The Budget names the cost of all libraries and their visitors. Those on their way have a library as their purpose when the map follows them.

**Whether it pays.** In the sample town with about 160 people, 24 wanted to come and nearly 23 did. Its homes got 11 points better. Short hours were enough for 3,000 ticks, and longer hours brought nobody else. The city itself earned nothing from it.

**What can go wrong.** Without money, on a taken cell or away from roads, nothing is built and nothing is paid. If streets are cut off or crowded, fewer people come, and the library is worth less.

**Who owns it.** `Libraries` in `engine/prism/city/src/libraries.rs` owns where libraries are, their hours and their last visitors. `LibraryAccess` there works out who uses which, and is never saved. `city/src/city/libraries.rs` works out who wants to come. `Travel` sends them on their way and tells how many find one.

**Its pictures.** `library` in `engine/prism/art/src/landmarks.rs` is the model, with three looks. See [rendered sheets](art/ASSET_BIBLE.md#rendered-sheets).

**Saves.** An optional field, without a new format. See [the save format](SAVE_FORMAT.md#libraries).

**Not there yet.** Museums, theaters, clubs and other places for leisure. Libraries do not change what residents think of the mayor, nor what they learn.
