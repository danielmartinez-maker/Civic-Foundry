# Search

The **Search** button at the left, or the key `/`, opens a field that finds things while players type. Enter goes to the first, and a click to any other.

| It finds           | And then                                                                                        |
| ------------------ | ----------------------------------------------------------------------------------------------- |
| Tools              | Picks the tool                                                                                  |
| Panels, and parts  | Opens the panel at that part                                                                    |
| Map layers         | Shows the layer                                                                                 |
| Problems of now    | Goes where players can act, as from the [news](UX04_CITY_NEWS.md)                               |
| What is on the map | Goes there and selects it: utilities, services, parks, stops, depots, and firms by what they do |

**How it matches.** Every typed word must be the start of a word of the name, in any order. Other words work too: "loan" finds bonds. What is called like that comes first, then what only has to do with it. The list has at most 20 entries and says how many more there are.

**Who owns it.** `engine/prism/game/src/search.rs` has the names and the words, and only reads the city. Tests check that each tool, part and layer in it is in the page, and that no layer is missing. `engine/prism/web/src/search.rs` is the panel. Nothing is saved.

**Not there yet.** Homes, streets, districts, transit lines and people. Land parcel layers are not in the list either. The list does not change by itself while the city runs, only when players type or open the panel again.
