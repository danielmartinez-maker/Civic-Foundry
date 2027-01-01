# Leased fields and timber

The city owns land where nobody builds. It can lease it to farmers, and have wood cut in its forests. Players choose both in the City panel.

## Fields

All land without streets, zones, buildings, water or forest where something grows can be fields. Loam and alluvial soil are best; clay gives 70% of that, peat 60% and sand 30%. Farmers pay about $0.20 a month for a cell of the best soil, on average over a year: most in autumn, and nothing in winter. Land that is zoned or built on is no field any more.

| Crops                     | What farmers pay | The soil                                 |
| ------------------------- | ---------------- | ---------------------------------------- |
| Grain every year          | 30% more         | Loses 1.5 points each month, down to 40% |
| Something else every year | As usual         | Gets 1 point back each month             |
| No fields                 | Nothing          | Gets 1 point back each month             |

After a bit more than a year, worn soil makes grain worth less than a rotation.

**Droughts** take up to 60% of a crop. The city can give water to the fields: then a drought takes up to 10%, and the water costs $0.05 a month for each cell of the best soil. People come first, so fields only get water in months in which the plants make more than all buildings need. In other years it costs nothing.

## Forests

| Cutting | In a month                 | In the long run                                                          |
| ------- | -------------------------- | ------------------------------------------------------------------------ |
| None    | Nothing                    | Forests grow back                                                        |
| Careful | 2% of the trees that stand | About two thirds of the trees stand, and the city gets money every month |
| Heavy   | 8% of the trees that stand | Hardly any tree is left, and little money comes in                       |

All trees of a cell are worth $30. Forests grow back by how many trees are left: fast with half of them, slowly with few or nearly all. Up to 15% fewer visitors come to a city without old trees.

**What players see.** The City panel says what farmers and buyers of wood would pay or paid last month, how good the soil is, how many trees stand, and whether fields get water in a drought. The money is in the cash statement of the Budget panel, as "Leased fields" and "Timber".

**Who owns it.** `Fields` and `Woods` in `engine/prism/city/src/fields.rs` and `woods.rs` have the choices, the soil and the trees. `City` counts the empty land and pays what comes in to `Treasury` once a month, in `city/land_use.rs`. Soil and plants on the map stay as they are.

**Saves.** The optional fields [`fields` and `woods`](SAVE_FORMAT.md#fields-and-woods). Older cities use none of their land.

**Not there yet.** Fields and cut forests on the map, soil that differs by place, livestock, farm workers, trade in water rights, and food from the city's own fields in its shops. The numbers are first guesses.
