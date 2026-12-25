# Road bridges

Players build bridges with the usual road tools. Where a new road crosses water, it is a bridge there. Nothing else can be built on water.

| | On land | Each cell of a bridge |
| --- | --- | --- |
| Local road | $40 | $400 |
| Collector road | $65 | $650 |
| Arterial road | $100 | $1,000 |

On land, difficult ground makes roads more expensive. On water it does not matter, as the price is for piers and a deck. While players draw a road, the page says how much of it is a bridge and what all of it costs. The Inspector says **Bridge over water** for a cell of a bridge.

**What works as on land.** Speeds, lanes, junctions, tolls, noise and closures. A bridge can also end in the water or cross another one at a junction, since a map has one road for each cell. The Bulldoze tool removes bridges.

**Floods** only cover land, so they do not close bridges. The streets that lead there can be closed.

**The river of Mountain Valley** runs on below the first road of new cities. Older cities keep their land, with the bank of earth that the road was on.

**In 3D**, on the page **Build in 3D**, decks rise from bank to bank with rails and pillars. Collector and arterial roads that go straight on for 3 to 7 cells of water have green arches, and those with more hang on red towers with cables. See [the 3D view](adr/0006-real-3d-view.md). Only the picture depends on that. The usual map shows the road on the water.

**Who owns it.** `Roads` in `engine/prism/city/src/roads.rs` decides where a road can be and what it costs. Whether a cell is a bridge is not kept anywhere: it is one if it has a road and water. `engine/prism/view/src/bridges.rs` only makes the picture.

**Saves.** No new field and no new format. `roads.cells` can now have cells with water. Versions of the game before this refuse such a save, as they do for every road where nothing can be built.

**Not there yet.** Dams, boats that need clearance, bridges over other roads, upkeep of bridges, and a time for building them.
