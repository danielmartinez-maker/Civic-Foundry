# Scarce goods in the region

In some years, one kind of goods is scarce in the region around the city. It then costs more to bring it in. Players cannot prevent this, but a city whose own firms make and sell goods suffers less.

**When it comes.** From the third year on, about 3 in 10 years have a shortage of raw materials, of factory goods, or of goods for shops. It lasts 150 to 300 ticks, which is three to six months. Hard cities have more of them, easy ones fewer, and the sandbox has none. Whether and when it comes follows from the seed of the map and the year.

**What it does.** Goods from the region cost 15 to 40% more. After half of the time, prices fall back a little in each tick until they are as usual.

- Firms that buy from the region pay more and earn less. Weak ones may have to close.
- Firms in the city that sell the same goods keep their prices, so more buyers choose them.
- No firm in the city makes raw materials. [Subsidies](ECO04_SUBSIDIES.md) can keep factories open.

A load costs what it costs in the tick in which it arrives.

**What players see.** The top of the Economy panel says what is scarce, how much more it costs, and when prices fall. A message warns 50 ticks before, and another one comes when it begins.

**Who owns it.** `engine/prism/city/src/shortages.rs` works out shortages, as `slumps.rs` does for [bad times in the region](REG05_SLUMPS.md). The economy adds the surcharge to offers and loads from the region. Nothing is saved.

**Not there yet.** Goods that do not arrive at all, disasters outside of the city, exports that earn more, and shops that raise their prices. The numbers are first guesses.
