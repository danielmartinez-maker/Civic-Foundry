# A board for water prices

The mayor can hand the prices of water and sewage to a board of experts. The choice is in the Budget panel, above the water charges, and costs nothing.

**What the board does.** After each settlement it looks at what water and sewage brought in together, and at what water plants cost. It wants the lowest price that covers this cost: nothing, $0.05, $0.10, $0.25 or $0.50 for each unit, and the same for water and sewage. It moves by one step a month at most. If nobody pays, it leaves the price as it is. The mayor still decides [what firms pay](UTL09_WATER_CHARGES.md) compared with homes, and whether [households with low incomes](UTL09_SOCIAL_TARIFF.md) pay less. There is no [base fee](UTL09_WATER_CHARGES.md) while it decides.

**What the city gets and gives up.** People mind high prices half as much, as they know that nobody earns from them. This counts for how attractive the city is and for what residents think of taxes. But the city can no longer earn money with water, nor make it free. The board stays for a year at least. Then the mayor can take the prices back, and they stay as they are until the mayor changes them.

**What players see.** What water plants cost, what the board asks and what this brought in, and from when on the mayor can take the prices back. While there is a board, the two lists of prices cannot be changed.

**Who owns it.** `UtilityBoard` in `engine/prism/city/src/utility_board.rs` owns whether there is a board, and works out prices. `WaterCharges` and `SewageCharges` still own the prices.

**In saves.** `utilityBoard`; see [the save format](SAVE_FORMAT.md#utility-board).

**Not there yet.** Boards for power, waste and transit, members of a board whom the mayor picks, and boards that decide what to build. The numbers are first guesses.
