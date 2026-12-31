# Search

The **Search** button at the left, or the key `/`, opens a field that finds things while players type. Enter goes to the first, and a click to any other.

| It finds           | And then                                                                                        |
| ------------------ | ----------------------------------------------------------------------------------------------- |
| Tools              | Picks the tool                                                                                  |
| Panels, and parts  | Opens the panel at that part                                                                    |
| Map layers         | Shows the layer                                                                                 |
| Land parcels       | Shows that layer: Cadastre, Zoning envelope or Redevelopment                                    |
| Problems of now    | Goes where players can act, as from the [news](UX04_CITY_NEWS.md)                               |
| What is on the map | Goes there and selects it: utilities, services, parks, stops, depots, and firms by what they do |
| Homes              | Goes there. Only homes people live in                                                           |
| Streets            | Goes there. The name is the kind of road and where it is                                        |
| Districts          | Goes to the first cell of that district, named as in the City panel                             |
| Transit lines      | Opens the line and goes to its first stop                                                       |
| People             | Goes to the home of someone with that name                                                      |

**How it matches.** Every typed word must be the start of a word of the name, in any order. Other words work too: "loan" finds bonds. What is called like that comes first, then what only has to do with it. The list has at most 20 entries and says how many more there are.

**Who owns it.** `engine/prism/game/src/search.rs` has the names and the words, and only reads the city. Tests check that each tool, part and layer in it is in the page, and that no layer is missing. `engine/prism/web/src/search.rs` is the panel. Nothing is saved.

**While the city runs.** The list does not change by itself. It changes when players type or open the panel again.

## Street directory

Every east–west stretch of at least two adjacent road cells takes its row’s street name. North–south stretches take their column’s avenue name. At a corner or crossing the Inspector gives both. For example, type **Alder Street & Birch Avenue** when both meet in your city. A named street result shows the endpoints of one continuous stretch and takes you to its middle. If a street has gaps, the pieces appear separately. Search **street directory** to browse. A single isolated road cell has no street name yet. These are automatically assigned grid names, not player-renamed streets; they don’t affect traffic or property values.
