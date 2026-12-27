# Trees along streets

The city can plant trees along all of its streets. Players choose that in the City panel, under Trees along streets. Bridges have no room for trees.

**They need time.** Trees grow 2% a month, so all streets have big trees after 50 months. If the city stops caring for them, 1% die each month.

**What they do.**

- They clean the air. A street full of trees cleans it 40% as much as a forest or a park of the same size. See [Air pollution](ENV02_AIR.md).
- They give shade. It is up to 1.5 °C cooler, depending on how many of the cells around a building are streets. So buildings need less power for cooling, and [heat waves](RSK01_HEAT_WAVES.md) are less dangerous.

**What they cost.** $4 a month for each cell of a street until all trees are grown, and up to $1 for care. After that, only care is left.

**What players see.** How far the trees are, how dirty and how hot it is at home with and without them, now and in the end, and the price.

**Who owns it.** `StreetTrees` in `engine/prism/city/src/street_trees.rs` owns whether the city cares and how far the trees are. Streets stay with `Roads`; air and heat are worked out with the trees of now.

**Saves.** The optional field [`streetTrees`](SAVE_FORMAT.md#street-trees), absent if there are none and the city plants none.

**Not there yet.** Trees that are seen on the map, trees in single streets, and streets that get their first trees later than others: a new street has at once the trees that all others have. The numbers are first guesses.
