# Playing with the keyboard

Every tool on the map works without a mouse. Press `?`, or **Show all keys** in the menu, for a list of all keys.

**Building.** Pick a tool with its key, or with Tab and Enter. Hold Shift and press the arrow keys to mark a cell. The first press starts from the cell that was selected last, if it is in sight, or else from the middle of the map. The arrows go the way they point on the screen, however the map is turned, and the map follows the marked cell. The note beside it says what the tool would do there and what that costs. Enter does it. Esc stops.

| Tool            | What Enter does                                                                                          |
| --------------- | -------------------------------------------------------------------------------------------------------- |
| Inspect         | Shows the cell in the Inspector                                                                          |
| Roads           | Once for the start and once for the end. Esc forgets the start. The next road can start at the last end. |
| Zones           | The arrows already draw the area from where they started. Enter zones it.                                |
| Everything else | What a click does                                                                                        |

To start an area at a certain cell, mark it with Inspect before you pick the zone.

**Other keys.** Shift and a digit from 1 to 7 opens a panel, or closes it. Plus and minus zoom. Comma and period make time slower and faster. Ctrl+S saves the city. All other keys do what they did before.

**When keys do something else.** Fields and buttons keep their keys while they have the focus, so typing in the search never builds anything. After you pick a tool with Tab and Enter, the focus goes to the map, and Esc brings it back to the button. The mouse takes over when it moves. Holding Enter builds only once.

**For screen readers.** The line above the tools says where the marked cell is, what the tool would do there and what to press.

**Other keyboards.** Shift and a digit goes by where the key is, not by what it writes. Where digits need Shift, as in France, they pick tools, and panels open with Tab and Enter instead.

**Who owns it.** `engine/prism/game/src/keys.rs` says what each key does and has the list for players. A test checks that each key in the list works. `engine/prism/web/src/map.rs` marks cells and uses the tools, through the same function as a click. The marked cell belongs to the page: it is never saved, and cities do not change because of it.

**Change a shortcut.** Open **Show all keys → Change keyboard shortcuts**. Choose a tool, panel, map or time action, pick a letter, number or Shift + letter, and choose **Apply shortcut**. If a shortcut belongs to another action, change that action first or give it **No shortcut**. **Default shortcut** restores one action if its key is free; **Restore all defaults** clears the whole profile. Tab, Enter, Esc, Shift + arrows, save, undo and redo are fixed so you can always navigate and recover. A shifted letter may be assigned separately from its plain letter. Rebinding an action releases all its original aliases (including the Search aliases).

These choices stay in the browser profile, across cities and reloads, and do not travel with exported city files. If storage is blocked, the editor says that changes last only for this session.

**Planning ruler.** Inspect any cell and open Planning ruler in its Inspector. Choose Set start here, then inspect another cell with a pointer or Shift + arrows and Enter. The pinned origin stays while inspecting. The ruler shows horizontal center-to-center distance, the column and row spans in actual terrain meters, and the inclusive rectangular grid footprint (number of cells and area in square meters). The footprint includes both endpoint cells and can include water or other unbuildable terrain. This is not a parcel survey, route distance, travel time, or building cost. Choose Set start here again to repin, or Clear ruler to cancel; focus returns to the ruler controls. The ruler does not build anything, change the city or consume an undo step, and a new or loaded city clears it.

**Not there yet.** Gamepads and further planning tools.
