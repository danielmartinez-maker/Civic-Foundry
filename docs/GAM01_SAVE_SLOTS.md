# Save slots

The menu has a list "Saved cities" with five slots and the last autosave. Each says how many citizens the city has, how much money, at which tick it was saved and when. Players save to a slot, load it or delete what is in it.

**Nothing is lost by accident.** Saving to a slot with a city and deleting one ask first, focus “Keep it,” and ignore repeated keyboard activation. Loading does not ask, as with the button Load, and replaces what was not saved. If a slot is damaged, the game says so and the city on the map stays.

**Autosave.** After five minutes, the game keeps the city by itself, if a tick passed or the player changed something since the last successful autosave. A rejected action does not count. A failed write retries at the next interval even if the city remains paused. It has a place of its own and never touches a slot. The latest autosave always holds one city, so a new city replaces that copy after its first five minutes. Players can opt in below Saved cities to keep two previous autosaves. It is not made when the page closes: up to five minutes of play can be lost. In a browser on the test machine, it made one frame about 20 ms long in the populated town.

**Previous autosaves.** Toggle “Keep two previous autosaves” in Saved cities (off by default). Each successful automatic save retains the exact previous compressed or plain bytes and its date/tick metadata, shifting the older copy into the second position. At most two historical snapshots remain, even across cities and browser sessions. This uses extra local storage; if a rotated write fails, the entire transaction rolls back and the latest and previous copies remain, with the usual warning and retry. Turning retention off stops rotation and keeps any previous copies; clearing them requires a separate explicit confirmation. Named slots and the top-bar quicksave are not altered. Select a historical row to download its exact bytes, or confirm Load to discard unsaved live progress and recover that snapshot. The chooser refuses changed historical metadata instead of opening a stale selection. These are local browser backups, not archival protection against clearing site data. Export cities you want to keep elsewhere.

**Save and Load** in the top bar work as before and have a place of their own. They do not show in the list. Save (including Ctrl/Cmd+S and named-slot saves) is unavailable until the player starts or loads a city. If several loads are pending, only the newest load can replace the live city.

**Where they are.** In the database `civic-foundry` of the browser (IndexedDB), since the storage of the regular save has room for about five cities of 1 MB, and this has more. The store `cities` has the packed cities, about 0.75 MB each in the populated town, and `abouts` a line about each for the list. Both change together or not at all. A slot holds a usual save, so [the save format](SAVE_FORMAT.md) and its checks apply. Clearing the data of the site deletes them. All tabs with the game share the slots, and the last one to save wins.

**Without a database**, as in some private windows, the menu says that there are no slots, and the game says once that it cannot autosave.

**Who owns it.** `engine/prism/game/src/slots.rs` decides what a click does and shows the list. `engine/prism/web/src/slots.rs` reads and writes the database.

**Files.** Each city in a slot has a button that downloads it. See [Saves as files](GAM01_SAVE_FILES.md).

**Not there yet.** Names for slots, saves in a cloud, and scenarios.
