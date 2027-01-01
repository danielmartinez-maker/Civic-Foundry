# Compensation for private buildings

A city can tear down any building with the bulldozer. If the building is not its own, it has to pay.

**What it costs.**

- The owner gets what the building is worth now, without the land, which they keep. That is the same worth that the land market uses. It follows from the rent that people pay there, how well the area does, the condition of the building and repairs that are overdue.
- Everyone who lives or works there gets $250 for moving.
- For a building that is not finished, the owner gets the part of the building costs that was spent so far.
- Homes that the city built, parks, services and streets cost nothing to remove.

**Firms.** The firm inside [moves to an empty building](URB05_FIRM_MOVES.md) if it can.

**What players see.** Before they click, the bulldozer says what the owner gets, what moving costs, and both together. The Inspector has the sum too. In the Budget panel, the payment is part of capital construction. Undo brings back the building and the money.

**Without enough money,** nothing is torn down and nothing is paid. Protected buildings stay, whatever the city would pay.

**Who owns it.** The rules are in `engine/prism/city/src/compensation.rs` and `engine/prism/city/src/city/compensation.rs`. The money leaves `Treasury`. If the owner of the land has an account in the property ledger, it goes there. Nothing new is saved.

**Not there yet.** Environmental review, courts that decide about the price, and taking land without a building.
