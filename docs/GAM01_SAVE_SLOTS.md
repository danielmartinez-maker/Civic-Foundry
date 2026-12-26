# Save slots

The menu has a list "Saved cities" with five slots and the last autosave. Each says how many citizens the city has, how much money, at which tick it was saved and when. Players save to a slot, load it or delete what is in it.

**Nothing is lost by accident.** Saving to a slot with a city and deleting one ask first, focus “Keep it,” and ignore repeated keyboard activation. Loading does not ask, as with the button Load, and replaces what was not saved. If a slot is damaged, the game says so and the city on the map stays.

**Autosave.** After five minutes, the game keeps the city by itself, if a tick passed or the player changed something since the last successful autosave. A rejected action does not count. A failed write retries at the next interval even if the city remains paused. It has a place of its own and never touches a slot. There is only one, so a new city replaces the autosave of the one before after its first five minutes. It is not made when the page closes: up to five minutes of play can be lost. In a browser on the test machine, it made one frame about 20 ms long in the populated town.

**Save and Load** in the top bar work as before and have a place of their own. They do not show in the list. Save (including Ctrl/Cmd+S and named-slot saves) is unavailable until the player starts or loads a city. If several loads are pending, only the newest load can replace the live city.

**Where they are.** In the database `civic-foundry` of the browser (IndexedDB), since the storage of the regular save has room for about five cities of 1 MB, and this has more. The store `cities` has the packed cities, about 0.75 MB each in the populated town, and `abouts` a line about each for the list. Both change together or not at all. A slot holds a usual save, so [the save format](SAVE_FORMAT.md) and its checks apply. Clearing the data of the site deletes them. All tabs with the game share the slots, and the last one to save wins.

**Without a database**, as in some private windows, the menu says that there are no slots, and the game says once that it cannot autosave.

**Who owns it.** `engine/prism/game/src/slots.rs` decides what a click does and shows the list. `engine/prism/web/src/slots.rs` reads and writes the database.

**Files.** Each city in a slot has a button that downloads it. See [Saves as files](GAM01_SAVE_FILES.md).

**Not there yet.** Names for slots, saves in a cloud, several autosaves, and scenarios.
