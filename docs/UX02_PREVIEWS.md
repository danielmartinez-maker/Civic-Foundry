# Previews of edits

With a tool in hand, players let the pointer rest on the map, and a note beside it says what the tool would do there and what that costs: "Hospital: $65,000", "Local road, 7 cells: $377" or "Remove pocket park: free". If it cannot be done, the note is red and says why.

**In the middle of a drag** the note is about the whole road or area so far. Escape gives it up, as before.

**When only the money is missing**, the note also says what the edit costs and what the city has.

**The preview is what happens.** The game tries the tool on a copy of the city, with the same code as for the real edit, and compares the copy with the city. So there is no second set of rules or prices. The city itself, its save and its future are not touched. The recorded cities in `engine/prism/game/tests/played/` check, for every edit with a tool, that it does and costs what the preview said.

**When it is tried.** After the pointer has been on the same cell for a tenth of a second, and again each second while time runs, as the money changes. In a browser on the test machine, the longest frame with a preview took 2 to 7 ms with the usual map. After an edit, the note stays away until the pointer moves to another cell, as players know that the place is taken now.

**Who owns it.** `engine/prism/game/src/preview.rs` tries the tool and finds the words. `engine/prism/web/src/preview.rs` decides when, and places the note. Nothing of it is saved.

**Not there yet.** A note for areas that are zoned with the keyboard, where the line above the tools says how many cells would be zoned. What an edit leads to later, such as traffic, upkeep or how residents like it.
