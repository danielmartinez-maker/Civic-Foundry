# Mods, and the game's own data

## What players do

- In the City panel, under **Mods**, choose **Add a mod** and pick its file. **Download an example** gives you a file to start from.
- New buildings come up on empty lots, and new firms can choose the new trades. What stands already stays as it is.
- The Inspector offers sets of rules for policy areas, those of the game and those of mods.
- A city can have eight mods. A mod stays for as long as the city, because its buildings can stand anywhere. **Undo** takes back the last steps, as for other choices.

If a file has a mistake, the game names the thing, the field and what is allowed, and the city stays as it was.

## What a mod is

One JSON file. The names of fields that do not exist are refused, so that spelling mistakes do not go unnoticed.

| Field             | What it is                                                                                                           |
| ----------------- | -------------------------------------------------------------------------------------------------------------------- |
| `format`          | `1`                                                                                                                  |
| `id`              | Small letters, digits and underscores. All ids in the mod start with it and an underscore.                           |
| `name`, `version` | What players read                                                                                                    |
| `needs`           | At most 8 other mods that the city must have already: the `id` of each and, if it matters, the oldest `version`      |
| `conflicts`       | At most 8 ids of mods that cannot be in the same city                                                                |
| `buildings`       | At most 32: zone, size, homes and jobs, uses, stories, costs, rents and what they need                               |
| `goods`           | `id`, `name` and the usual `price` of a unit in dollars, from 1 to 1,000. All mods of a city together can have four. |
| `trades`          | At most 16 lines of business                                                                                         |
| `policies`        | At most 16 sets of rules for policy areas                                                                            |

A trade has a `kind`, one of those that firms have: `retail_local`, `wholesale_logistics`, `light_manufacturing`, `assembly_manufacturing` or `office`. The kind decides in which buildings and sectors such firms are and with whom they compete. `jobs`, `productivity`, `storage` and `stock` say how large a firm is and what it keeps. `uses` and `makes` are the goods and units of a cycle of work. Shops only have `uses`, offices neither, but `fees`. So a chain is a trade that makes a good and another that uses it. What nobody in the city makes comes from the region, at its price there.

The limits of all numbers are in `engine/prism/city/src/definitions.rs`. The example is `engine/prism/city/content/example-mod.json`: a terrace, flowers with a nursery and a florist, and rules for a garden village.

## Mods that need others

A mod can use goods of another one, so it can say that it `needs` that one: `"needs": [{ "id": "garden_city", "version": "1.2" }]`. Without that mod, the game refuses the new one and says which to add first. It compares versions number by number, so 1.10 comes after 1.9, and 2 is the same as 2.0. A mod whose version has other letters is too old for everyone who asks for a version.

If two mods do not go together, one of them has to say so under `conflicts`. Then the city refuses whichever comes second.

The same rules hold when a save opens. Mods stay for as long as the city, so nothing that another mod needs can go away.

## What mods cannot do

- Change or remove things of the game.
- Add zones, sectors, services, utilities, streets or kinds of transit.
- Bring pictures. New buildings look like those of the game with the same zone and size.
- Run code.

## The game's own data

`engine/prism/city/content/stock.json` has the buildings, goods, trades, sectors and sets of rules of the game, in the same form as in mods. `numbers.json` next to it has what services, utilities, streets, vehicles, stops and depots cost and can do. The game reads both when it starts. A test checks `stock.json` by the rules for mods.

Other numbers, such as the weights in opinion or the steps of taxes, stay next to the code that uses them.

## Saves

`mods` has the files of the mods as they are, in the order in which the city got them. So a save has all that it needs, and opens on another computer. That is also why nothing has to stand in for a missing building.

- A firm in a trade of a mod has its id as `trade`.
- Goods of mods are `extra1` to `extra4`, in the order of the mods.
- The lists of prices are longer than three if a good of a mod costs more or less than usual.

All of this is absent in cities without mods, so the format stays 2. Versions of the game from before do not know mods and cannot open a save with buildings or goods of a mod. A save is refused if a mod breaks the rules, if a building is unknown, or if a firm deals in something that no mod brings.

## Where it is

`Definitions` in `city/src/definitions.rs` has all that a city can have, and `City::definitions` hands it to those who ask. `domain/src/mods.rs` has the form of the files, `game/src/panels/mods.rs` the texts.
