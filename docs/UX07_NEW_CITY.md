# A new city from the menu

Players who open the game choose a level and a place to start. Until now, a player who had a city could only do that by loading the page again.

**How it works.** The menu of a running city has the button **Start a new city**. It shows the level, the places to start, and what is lost: everything since the last save. **Keep this city** or Esc goes back to the city, which has not changed. Looking at the choices or picking a level does nothing to it.

| Start           | What it is                               |
| --------------- | ---------------------------------------- |
| Starter city    | A few roads, without buildings           |
| Populated city  | A town that is already full of life      |
| Market Street   | A small historical task about a bus line |
| Mountain Valley | An empty river valley below a ridge      |

Cities that were saved stay as they are, until the player saves the new one in the same place. The [autosave](GAM01_SAVE_SLOTS.md) has only one place, so the new city replaces it after five minutes.

**Also fixed.** Picking a level in the first menu counted as starting a city. From then on, Save could replace the last city with an empty one.

**Who owns it.** `engine/prism/web/src/menu.rs` shows the menu, `engine/prism/web/src/city.rs` opens the cities. The simulation is unchanged, and nothing new is saved.

**Not there yet.** Maps that the game makes at random, names for cities, and a list of several autosaves.
