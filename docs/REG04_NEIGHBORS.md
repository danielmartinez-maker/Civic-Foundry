# Taxes of other towns

People and firms compare the city with towns nearby. If those take less, the city's taxes seem higher, and fewer come. If those take more, the city can take a little more, too.

**What towns take.** In the first two years they take 10% of homes, shops and industry, like a new city. Then their councils decide every two years, on between 6 and 14%, and separately for homes and for firms. What they decide follows from the seed of the map and the year.

**What it changes.** Residents and firms feel half of the difference to 10%. A rate of 10% seems like 8% when other towns take 14%, and like 12% when they take 6%. This counts for the demand for homes, shops and industry, and for people who think of opening a firm. What the city gets does not change: it still takes the rate that the mayor set.

**What players see.** Below the tax rates in the Budget panel, what towns nearby take, how the city compares, and when towns decide again.

**Who owns it.** `Neighbors` in `engine/prism/city/src/neighbors.rs` works out what towns take. Demand and the economy ask it how high a rate seems. Nothing is saved.

**Not there yet.** Towns that answer to what the city does, joint authorities, firms that move away to a cheaper town, and other towns on the map. The numbers are first guesses.
