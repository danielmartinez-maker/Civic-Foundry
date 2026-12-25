# Text size and contrast

In the panel of map layers, **Text size** makes all texts and panels 115%, 130% or 150% as large. The map keeps its size. **Contrast: Strong** makes panels plain dark blue or white with clear edges, and texts white or black.

**What it goes for.** The bar at the top, the panels on both sides, the tools, messages, notes at the pointer, the menu and the lessons. Lists that a browser opens itself keep the size of the browser.

**Small windows.** Larger panels leave less room, so the page counts as a smaller window: it leaves out words beside icons, puts the names of panels in two columns and makes the buttons of tools about as large as before. In the smallest window of the desktop game, 1100 by 700, all controls stay on the screen or can be scrolled to at every size.

**How much contrast.** Texts in the usual look have a contrast of at least 4.5 to 1 with what is behind them, and large ones 3 to 1, as WCAG 2.2 asks for level AA. With strong contrast it is 7 and 4.5 to 1, as for level AAA. For that, the blue of all panels became a little darker. A browser test measures both in every panel and at every size. Buttons that cannot be used now are exempt, as in WCAG, and texts on the map are not measured.

**What the game remembers.** The browser keeps both choices for all cities. Until players choose a contrast, the game follows their system. Saves and the simulation do not know about it.

**Who owns it.** `engine/prism/game/src/reading.rs` has the sizes and says which rules for small windows hold. `web/src/reading.rs` tells the styles with `--size`, `data-room` and `data-contrast` on the page. Styles must not ask for the size of the window with `@media` or use `vw` and `vh` directly: `data-room`, `--vw` and `--vh` take the size of panels into account.

**Not there yet.** Texts on the map keep their size, and screen readers cannot read the map. People with low vision have not tried it yet.
