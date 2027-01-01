# Undo and redo

Players can take back what they did with a tool on the map and what they chose in the panels and in the Inspector: with the Undo button next to the groups of tools, or with Ctrl+Z (Cmd+Z on a Mac).

**The whole city goes back.** It returns to just before the edit, with its money, its residents and its clock. Everything that happened since is taken back too. The button says which edit it takes back, and how many months of play go with it.

**How far.** One edit after another, up to ten, and fewer if the city is very big. An edit can be taken back for twelve months of the game, which are a minute at normal speed. An older one stays, as too much play would be lost.

**Redo.** What was undone can be done again, with the Redo button, Ctrl+Y or Ctrl+Shift+Z. The city is then as it was when the edit was undone, with all that had been played until then. If the city went on after the undo, that play goes, and the button says how many months. Undo brings it back. Redo is there for twelve months of the game, and until the next edit or choice that works.

**What counts.** Only tools that worked. Looking with Inspect and edits that the city refused are left out. A choice in a panel or in the Inspector, such as a tax, a bond, an answer to a petition or a new bus line, is a step of its own with its own name: "Undo Tax on homes". Several values of the same field at the same moment are one step, so one undo brings back the value from before all of them. A choice that changes nothing is no step. Settings of the game itself, such as text size and sound, are not part of the city and stay. Another city, also one that is loaded, starts without any.

**The city goes on in the same way** as if the edit had never been made. Before each edit, the game keeps what it would write into a save, and undo loads that. Redo does the same with the city from before the undo. Together they keep at most ten cities. Before a choice it does the same, and compares the city from after it with that. In a browser on the test machine, a whole edit took 20 to 30 ms with the usual map, and undo 50 ms. The speed of the game, the camera and the selected cell stay as they are.

**Who owns it.** `Undo` in `engine/prism/game/src/undo.rs`. It keeps cities from before and changes none: every rule stays with the city. The names of the choices are in `game/src/settings.rs` and, for the other controls, in `web/src/choices.rs`, which is the one place where controls of the panels pass on their way to the city. Nothing of it is saved. Each step also keeps what players did until then, so that a [recording](KRN06_RECORDINGS.md) has nothing that was taken back.

**Action history.** Open History next to Undo and Redo. It lists each available checkpoint separately, including repeated edits with the same name, with the number of edits, the destination tick and how much simulated play the city would discard. Select one with the mouse or Tab and Enter/Space. You can undo several edits together and then redo them separately, or the other way round. Each selection discards at most twelve months of play across the checkpoints it passes. The current speed setting, camera and selected cell are kept; the simulation waits while you look. Close or press Escape to leave without changing the city. Like Undo and Redo, history is only for the current session and clears when a city is loaded.

**Not there yet.** Reversing settings outside the city or forecasting downstream simulation consequences. What an edit does immediately and costs is shown before it is made; see [Previews of edits](UX02_PREVIEWS.md).

The combined college partnership and factory purchase regression (`python tests/smoke/rust_cluster_history_smoke.py`) uses the shared settings registry for warehouse limits and trade promotion, makes a paid equipment purchase through the firm's existing ledger, and runs one production/learning interval. It restores exact whole-city checkpoints in both directions, including the original selector values, active partnership, equipment and money, then tests reload continuation at both desktop and compact viewports.

After a successful history restoration, read-only weather and stormwater forecasts are invalidated, as with a city load. Cancelling the history picker leaves forecasts intact. The regression `python tests/smoke/rust_history_weather_smoke.py` compares one actual dry inlet, paves it with a road, and restores it through the history picker and the ordinary Redo control; it checks that both storm snapshots are invalidated and recompute to exactly the corresponding restored state. Forecast calculations and city persistence remain unchanged.

The same history applies to integrated transfer fares and municipal rental covenants. Restoring a checkpoint restores the actual fare policy and the covenant and its expiry, and the inspector and Transit controls are refreshed from the restored city. The previous read-only fare settlement sample is cleared, just as the weather comparison is: sample the restored city again. Merely opening or closing history leaves the sample and city unchanged.

Filing a research patent appears as Research patent filing in History. Undo restores the prior disclosure register and treasury fee, and redo restores them both, without altering the research owner or Inspector focus behavior.

Writing and taking out a player note are distinct chronicle History edits even in the same month. Timed metro connection limits are named edits too; restoring a checkpoint recovers the actual vehicle dwell, waiting passenger state, settled fare records and selected receiving-line settings, without re-running a transport edit.
