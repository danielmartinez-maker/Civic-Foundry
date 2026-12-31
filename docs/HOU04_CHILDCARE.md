# Childcare

Children need someone to look after them. Without a place, a household with children keeps one adult from looking for work.

Pick the Childcare tool (}) and build a center on a free cell beside a road for $30,000. A new center has 20 places. Click it with Inspect to choose how many it has. A city can have any number of centers.

| Places | Staff | Cost each month |
| -----: | ----: | --------------: |
|     20 |     2 |            $160 |
|     40 |     3 |            $240 |
|     80 |     5 |            $400 |

**Who has a place.** Places belong to the city, not to a neighborhood. Children get them in the order of their homes, then of the kinds of household, then of the household numbers. Those without a home come last. A household with any child who has no place keeps one person who would otherwise look for work at home, an adult before a youth. Those people do not look for work.

**What it costs.** Every place costs money, used or not. The cost is part of the bill for services. If the city pays only a part of its bills, only that part of the places is open, rounded down. Those who work in a center are residents, as in other public buildings, so they are missing elsewhere.

**What players see.** The Inspector shows the places, the staff, the cost, how many children have a place and how many adults stay home. The City panel shows the same for all centers, or warns that adults stay home if there are children and no places. The Budget names the cost of all centers.

**What can go wrong.** Without money, on a taken cell or away from roads, nothing is built and nothing is paid.

**Who owns it.** `Childcare` in `engine/prism/city/src/childcare.rs` owns where centers are and how many places they have. Who lives where still belongs to `Households`. Who has a place and who stays home is worked out from both, and never saved. The labor market takes those adults out of the workforce.

**Its picture.** A center looks like a school. It has no model of its own yet.

**Saves.** An optional field, without a new format. See [the save format](SAVE_FORMAT.md#childcare).

**Not there yet.** Retirement already happens in the life cycle, and retired households live on a pension share of income. City pensions as a public cost, and other retirement income, remain HOU-04. Children do not travel to centers, and a place does not change schooling.
