# Sectors and equipment

## What changes for players

- **Equipment is real.** Every firm has machines, vehicles or shelves that wear out, and pays for new ones from its own cash. A firm without cash works on with old equipment and gets less done. That is why hard times show slowly: first the firm saves on machines, then it falls behind.
- **Fewer firms go bankrupt.** Before, every firm had to buy equipment at each settlement, also on credit, and it did nothing for them.
- **The Economy panel has "Sectors".** For each line of business it says how much of its work got done and what held it back: open jobs, ill workers, power and water, services, missing goods, full stores, too few buyers or old equipment. Below that it shows jobs, goods, equipment, cash and debt, with what came and what went.
- The Inspector says how good the equipment of a firm is.

## Rules

- Full equipment costs 50 cycles of the upkeep that the trade needs for each job. A tenth wears out between two settlements, so upkeep costs as much as before.
- Founders bring full equipment. A firm that adds jobs pays for theirs.
- At each settlement a firm pays its bills, and then buys what is missing: up to twice the usual upkeep, never on credit. Then it pays back debts.
- With a share *e* of its equipment, a firm gets *e*<sup>0.3</sup> of its work done: 93% with 80%, 81% with half. The rest is made up for by repairs and longer ways.
- A firm that loses jobs keeps its equipment, and buys none until it has worn down to what it needs. What a closed firm leaves behind is worth nothing.

Optional [factory tooling](ECO02_FIRM_EQUIPMENT.md) increases rated
manufacturing output for a limited number of productive shifts. It is a
separate short-lived enhancement, not replacement base equipment. Its price
counts once as sector cash spent and ledger capital expenditure; it does not
change the base-equipment stock or its wear and investment.

**What holds a firm back.** Work needs workers who are not ill, power and water, and city services. Only the scarcest of these counts, as before. Then come goods, room in the store and buyers. The shares of all reasons and of the work that got done add up to one.

## What always adds up

For each sector and any time, what is there now is what was there before, with what came and without what went:

| | Came | Went |
| --- | --- | --- |
| Jobs | opened | closed |
| Each good | brought by trucks, made | used or sold, sent, gone bad or left behind |
| Equipment | bought, or brought by founders | worn out, scrapped |
| Cash | earned, borrowed | spent, repaid, taken by owners at the end |
| Debt | borrowed | repaid, never repaid |

What is there now is always the sum over the open firms. The flows are counted where they happen. `invariants.rs` compares both, and a save where they do not match is refused.

## Prices and wages

[Prices and wages](ECO08_PRICES.md) already follow what is scarce, slowly and within limits. Nothing about that changes.

## Who owns it

Each `Account` in `city/src/economy/accounts.rs` has the equipment of its firm. `SectorBooks` in `city/src/economy/sector_books.rs`, a part of `Economy`, counts the flows of sectors. It decides nothing: no firm reads it.

## Saves

Two optional fields in format 2: `equipment` in an account, left out if nothing is worn, and `economyDomain.sectors`. Older saves start with full equipment and count from when they are opened. See [the save format](SAVE_FORMAT.md#sectors).

## How to check it

`cargo test -p prism-city sector_books` and `cargo test -p prism-city equipment` in `engine/prism`, and `check_sectors` in `tests/smoke/rust_play_smoke.py`.
