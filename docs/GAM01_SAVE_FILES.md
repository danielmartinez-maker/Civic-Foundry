# Saves as files

Cities in the browser are gone when somebody clears the data of the site. A file stays, and opens on another computer.

**Download.** In the menu, under "Saved cities", a button downloads the city on the map. Each city in a [save slot](GAM01_SAVE_SLOTS.md) and the autosave have a button too. The name says where the city comes from and at which tick it was, such as `civic-foundry-slot-2-tick-2692.json.gz`. A slot becomes a file as it is, even if the game cannot open it. A city that has stopped after an error of the simulation makes no file.

**Open.** "Open a city file" lets players choose a file. The game reads and checks all of it first. If the city on the map has progress that was neither saved nor downloaded, it then shows what is in the file and asks. If not, it opens the city at once. Opening a file changes no slot and not the save of the button Save.

**What the game opens.** Usual saves in [all formats that it knows](SAVE_FORMAT.md), packed with gzip or not. The name of the file does not matter.

**What it refuses.** Then the city on the map stays, and the menu says why:

- a file that is no save, is damaged or comes from a newer game,
- a file of more than 32 MB, or one that has more than 128 MB in it. The game stops unpacking there, since a small file can hold more than the browser has room for.

**Who owns it.** `engine/prism/game/src/save_files.rs` has the names, limits and the question. `engine/prism/web/src/save_files.rs` reads and writes files.

**Saves.** The format is unchanged. A file holds the same bytes as a slot.

**Not there yet.** Dropping a file on the map, several cities in one file, and saves in a cloud.
