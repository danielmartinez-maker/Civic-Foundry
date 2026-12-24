# Undo and redo

Players can take back what they did with a tool on the map: with the Undo button next to the groups of tools, or with Ctrl+Z (Cmd+Z on a Mac).

**The whole city goes back.** It returns to just before the edit, with its money, its residents and its clock. Everything that happened since is taken back too, also what the player changed in the panels, such as taxes, loans and bus lines. The button says which edit it takes back, and how many months of play go with it.

**How far.** One edit after another, up to ten, and fewer if the city is very big. An edit can be taken back for twelve months of the game, which are a minute at normal speed. An older one stays, as too much play would be lost.

**Redo.** What was undone can be done again, with the Redo button, Ctrl+Y or Ctrl+Shift+Z. The city is then as it was when the edit was undone, with all that had been played until then. If the city went on after the undo, that play goes, and the button says how many months. Undo brings it back. Redo is there for twelve months of the game, and until the next edit on the map that works.

**What counts. Only tools that worked. Looking with Inspect and edits that the city refused are left out. Changes in the panels and in the Inspector are not steps of their own. Another city, also one that is loaded, starts without any.

**The city goes on in the same way** as if the edit had never been made. Before each edit, the game keeps what it would write into a save, and undo loads that. Redo does the same with the city from before the undo. Together they keep at most ten cities. In a browser on the test machine, a whole edit took 20 to 30 ms with the usual map, and undo 50 ms. The speed of the game, the camera and the selected cell stay as they are.

**Who owns it.** `Undo` in `engine/prism/game/src/undo.rs`. It keeps cities from before and changes none: every rule stays with the city. Nothing of it is saved.

**Not there yet.** Steps of their own for policies, taxes, loans and transit lines. What an edit does and costs is shown before it is made, see [Previews of edits](UX02_PREVIEWS.md).
