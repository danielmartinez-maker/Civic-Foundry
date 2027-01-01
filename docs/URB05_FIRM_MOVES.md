# Firms that lose their building

If you tear down the building of a shop, an office, a warehouse or a factory, or a developer replaces it, the firm inside does not have to close. It moves if it can.

**Where to.** To the nearest building in use that suits firms of its kind, where nobody works and a road leads out of the city. Firms do not move to buildings that their owner gave up, or where another firm failed so lately that nobody else moves in yet. Of two that are equally near, the one further up or to the left on the map counts.

**What it costs.** A fifth of what its machines, vehicles and shelves are worth. The firm pays from its own money and borrows the rest, up to the debt that makes any firm insolvent. The movers come from outside the city.

**What it keeps.** Its workers, goods, equipment, money, debts and history. Everybody has a new way to work. Trucks that are on the way to it or from it turn back, and their orders wait for other trucks.

**When it closes.** If no such building is empty, or nobody lends it enough. Then its workers look for other jobs.

**What players see.** The Inspector says for each open firm what would become of it, for example "Without this building, the firm moves to (52, 32) for $756 and keeps its workers." The note beside the bulldozer says the same in a few words before you click. Undo brings everything back.

**What it means for a city.** An empty shop or factory nearby saves a firm and its jobs when you need its land. So build first, and tear down then.

**Who owns it.** `Economy` decides and moves firms, in `engine/prism/city/src/economy/moving.rs`. `City::firm_removal` in `city/src/city/firm_moves.rs` knows which buildings roads reach.

**Saves.** Nothing new: a firm already has the name of its building.

**Not there yet.** Firms do not move by choice, and the city cannot help them with the costs. What the city pays for [moving](LAW03_COMPENSATION.md) goes to the people, not to the firm. A building that a disaster makes useless still closes its firm. The numbers are first guesses.
