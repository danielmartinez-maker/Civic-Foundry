# Bad times in the region

In some years, people in the region have less money. They spend less in the city and buy less from it. Players can do nothing against a slump itself, but they can save money and support firms.

**When one comes.** From the fourth year on, one in four years has a slump. It lasts 150 to 300 ticks, which is three to six months. Hard cities have more of them, easy ones fewer, and the sandbox has none. Whether and when it comes follows from the seed of the map and the year.

**What it does.** Everything that people outside of their homes buy falls by 10 to 30%:

- Shops sell less.
- Factories send smaller loads out of the city.
- Fewer visitors come, so hotels earn less.

Weak firms may have to close. [Subsidies](ECO04_SUBSIDIES.md) help them through, and a lower [tax on profits](ECO04_PROFIT_TAX.md) leaves them more.

**What players see.** The top of the Economy panel says how the region does. A message warns 100 ticks before a slump, and another one comes when it begins.

**Who owns it.** `engine/prism/city/src/slumps.rs` works out slumps, as other modules do for storms and heat waves. Nothing is saved.

**Not there yet.** Good years, prices that rise, banks that lend less, and a region that falls behind for a long time. The numbers are first guesses.
