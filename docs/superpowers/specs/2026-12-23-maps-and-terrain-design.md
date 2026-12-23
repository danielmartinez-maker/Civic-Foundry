# Maps, terrain and natural resources

Status: approved by the owner on 2026-12-23.

## Intent

The owner asked for "highly detailed and realistic terrain", then: "I envision what Cities
Skylines does, lots of maps with different resources and terrains", then: designed maps,
"but make it more ambitious", and then: "Make it more ambitious, and upgrade the engine and
renderer so the XL maps become feasible". Players should pick a place, see at once that it is a real
landscape, and play differently because of it.

Everything not quoted above is a proposal by the author of this document.

## What exists (measured 2026-12-23)

- One starting map, 120 × 72 cells of 30 m, heights 8.7 to 110.5 m, steepest slope 4.7 %.
  Its sea is a straight strip over the last tenth of the columns.
- `terrain_generator.rs` has six presets made of four sine waves. Players cannot choose one.
- Soils, forest and scrub are mostly drawn at random per cell, so neighbors have little in
  common.
- `scene/ground.rs` draws flat tiles, tinted by slope. `Lay::logical` ignores height. Clicks
  use the inverse of that flat projection.
- Slopes trouble pedestrians and cyclists. They do not affect cars or what roads cost.
- There are no natural resources. Factories consume one good, `IndustrialInputs`.
- Drawing builds all triangles again and sends them to the graphics card in every frame.
- The simulation runs on the thread of the page, so a slow tick freezes the picture.

What limits larger maps, measured in headless Chromium on 4 cores. Runs of one kind ran at the same
time, so these are rough. The cities were new squares of streets with zones in them, over 40 or
60 ticks, and the largest was zoned only in part. Full cities will cost more.

| Empty map   | Opens in | Save as JSON |
| ----------- | -------- | ------------ |
| 120 × 72    | 0.07 s   | 4.3 MB       |
| 256 × 256   | 0.4 s    | 32.5 MB      |
| 512 × 512   | 1.7 s    | 130 MB       |
| 1024 × 1024 | 6.4 s    | 519 MB       |

| City on a 512 × 512 map | Mean tick | Worst tick |
| ----------------------- | --------- | ---------- |
| 48 × 48 cells           | 7 ms      | 47 ms      |
| 96 × 96 cells           | 20 ms     | 108 ms     |
| 192 × 192 cells         | 83 ms     | 372 ms     |
| 320 × 320 cells         | 169 ms    | 715 ms     |

A 96 × 96 city takes as long on a 120-wide map, so a tick depends on the city and hardly on the
map. At normal speed a tick has 100 ms. So saves break first (`localStorage` holds a few MB), then
large cities, then drawing. The land itself is not the obstacle.

## The whole program

Seven stages. Each is playable and merged on its own, and gets its own design and approval before
it is built. Only stage 1 is specified here in full.

1. **A new renderer, and land that looks real.** Built for XL maps from the start. Relief, blended
   ground, living water and sunlight, in every city, also saved ones. And the first designed
   map, Mountain Valley, at today's size, to show it.
2. **The XL engine.** Maps of up to 1024 × 1024 cells: 31 km a side, 121 times today's area. See
   below.
3. **Twenty maps and a picker**, in three sizes: 256, 512 and 1024 cells a side. Landforms made by
   rules and shaped by erosion, so that rivers cut valleys and coasts wind. Five climates:
   temperate, boreal, arid, tropical and alpine, each with its own ground and plants. A picker
   with a preview, a description, and ratings for building space, water, resources and
   difficulty.
4. **Land that matters.** Slopes change road costs and driving speed. Bridges, tunnels, cuttings,
   embankments and retaining walls.
5. **Natural resources.** Ore, coal, oil, gas, stone, fertile soil, timber and fish, on a map layer.
   Mines, wells, quarries, farms, forestry and harbors supply distinct chains of factories in
   place of imports. Some run out. Others renew, unless overused or polluted.
6. **A living world.** Day and night, seasons, snow, rain, fog, and floods that are seen where the
   simulation has them.
7. **Make your own.** Random maps with a seed to share, an editor, and maps as files.

The twenty maps: River Delta, Mountain Valley, Island Chain, Fjord, Dry Mesa, Lake Country, Great
Plains, Volcanic Coast, Canyon River, Highland Moor, Jungle Bay, Twin Rivers, Glacier Pass, Salt
Flats, Barrier Islands, Karst Hills, Crater Lake, Northern Archipelago, Oasis and Grand Estuary.

### What stage 2 must reach

Its own design settles how. These are its aims, not measurements.

- **Saves.** A 1024 × 1024 map with a 320 × 320 city saves into at most 60 MB, in the browser's
  database instead of `localStorage`. What can be worked out again from the land is left out, and
  cells are stored as packed numbers. This changes the meaning of saved fields, so rule 1 of
  [the save format](../../SAVE_FORMAT.md#when-the-save-format-may-go-up) requires a new one. All
  older saves still open.
- **Simulation.** A 320 × 320 city has a mean tick of at most 30 ms, by working out only what
  changed. Results stay the same, tick for tick, which tests check against today's.
- **No freezes.** The city runs in a thread of its own. The page keeps the picture, the camera and
  the controls, sends orders to the city and gets back what changed. No tick delays a frame.
- **Opening.** A 1024 × 1024 map opens in at most 5 s, with progress shown.
- **Memory.** At most 1.5 GB for the largest map with a 320 × 320 city.

If the aims for 1024 cannot be met, 512 × 512 (15 km a side) ships as the largest size and the
owner is told why.

## Approaches

- **A. Designed maps (picked by the owner).** Rules and a fixed seed per map, tuned by hand.
  Fixed in number, but each is fair and has a character.
- **B. Random maps.** Endless, but often bland or unfair. Comes back in stage 7 on A's rules.
- **C. Real height data.** Real, but often awkward to play, and needs sourcing and licenses.

For the renderer:

- **Rebuild it on WebGL 2 (chosen by the author).** Runs on all machines that run the game now.
  What limits it today is how it is used, not WebGL.
- **Move to WebGPU.** Newer and faster at some things, but not on every machine, so the game would
  need two renderers. The new one keeps the graphics calls in one place, so this stays possible.
- **An existing 3D engine.** A large dependency that fits neither the pictures nor the code.

For drawing relief in stage 1:

- **Raise the present isometric picture (chosen by the author).** Keeps all building art, the
  four views and the controls.
- **A free 3D camera.** All art is rendered from four fixed angles, so it would all be remade.
- **Shading only.** Cheap, but mountains would still look flat.

## Stage 1: land that looks real

### Goals

- Hills, valleys and cliffs are visible in all four views.
- A player can tell sand, rock, wetland, scrub, meadow and forest floor apart without a layer.
- No visible grid of squares on open ground at any zoom.
- The sea and shore look natural and move.
- Clicks, tools, layers and saves work as before.
- Drawing is ready for 1024 × 1024 cells, though such maps come with stage 2.

### Not in stage 1

Other new maps, the picker, larger maps for players, resources, slope rules, bridges, climates,
weather, and day and night. No change to the
simulation, to the save format or to dependencies.

### The first map: Mountain Valley

The starting map falls only about 100 m over 3.6 km. Drawn well, it is a gentle tilt without
cliffs. It stays as it is, and a second choice in the menu shows what the new land can do.

- 120 × 72 cells of 30 m: a river through a flat valley floor, foothills, and a rocky ridge
  600 to 800 m above it with some slopes over 60 %. At least 45 % of the cells are buildable
  with a slope below 10 %.
- It is a terrain raster that ships with the game and opens as imported maps do today, so it
  needs no new generator preset or save format. It is made by a committed script or Rust tool
  with a fixed seed. It starts empty but for one road from the southern edge, with the starter
  funds. That road crosses the river on a causeway, as there are no bridges before stage 4.
- In stage 3 it is remade at full size. Cities begun on this one keep their land.

### What would make it a failure

Pretty land that hides the city, a wrong cell under the pointer, or a game that stutters.

### The renderer

- Land and water are chunks that stay on the graphics card and are sent again only when they
  change. Heights and materials are textures that the shader reads.
- Everything that stands or moves is one instance of a few numbers instead of six corners, kept per
  chunk. Only what moves is sent in each frame.
- Only chunks in view are drawn. Far away, chunks have fewer triangles, without gaps between them.
- Players can zoom out until the whole map fits. Below zoom 0.3, trees become canopies painted on
  the land and small things vanish. Below 0.12, buildings become simple blocks in their colors.
  Changes from one to the other fade.
- A small map in a corner shows the land, streets and view, and a click on it goes there.
- If the graphics card loses its memory, all of it is sent again, as now.

### Relief

- Height at a corner of a cell is the mean of the cells that meet there. Between corners it is
  interpolated. All that is drawn takes its height from this one place in `game/src/scene/`.
- One meter is `39.2 / meters_per_cell` pixels at zoom 1, times an exaggeration of 2.5. If the
  highest land would rise over 640 pixels above the lowest, or more than 5 % of the cells would be
  hidden in any of the four views, the exaggeration is lowered, but never below 1. It is worked out when a city opens and stays the same until another opens, so that shaping
  land does not move the rest of the map.
- The sea and each lake are drawn level, each at the mean height of its own cells. Corners that
  touch them take that level, and lower land beside them is drawn just above it. Rivers follow
  their own cells downhill and never stand above their banks.
- Imported maps have meters and follow the same rule. Only old saves without meters
  (`legacy_compatibility`) use relative heights, over 160 pixels, with the scale fixed on opening.
- Streets, their wear, zones and layers are draped over the land.
- Buildings, sites, facilities, trees, people and vehicles stand upright at the height below
  them. A cell with a building or facility has a level pad at its mean height. Where it differs
  from the land beside it, an upright side on the edge of the cell joins them: earth, or stone
  where the drop is over 8 pixels. Such a side belongs to the higher cell. Streets have no pads.
- Land in front hides what is behind it. The author suggests a depth buffer to which only land
  writes, and a depth per object from its row. The builder may choose another way.
- Steep land that falls away from the viewer can be hidden, as in any game with a fixed view.
  Turning the map shows it.
- The housing layer, which has its own canvas, uses raised corners and leaves out hidden cells.
- A hidden selected cell keeps its outline, drawn faintly through the hill.
- A click picks the front-most land under the pointer. The keyboard and camera focus still
  reach every cell. The edges of the map show a cut through the earth down to the lowest land.
- `Show::default()`, which is compared with the TypeScript reference, stays flat. Relief belongs
  to `Show::rich()`, which the page uses.

### Ground

- Materials: meadow, lawn, dry scrub, forest floor, reedy wetland, sand, gravel, clay, peat,
  rock and cliff. Soil, plants, slope and distance to water decide their shares in a cell.
- Height, slope, distance to water and smooth fixed noise decide where patches lie. Soils and
  plants, averaged over 2 cells, only bias that, as averaging them alone would give the same mix
  everywhere. One or two materials dominate each place. Forest floor follows the cells that have
  trees. Patches blend without seams. The Inspector still reports the exact soil of the cell.
- Cliff appears from a slope of 35 % and is complete at 60 %.
- Built cells show lawn, and a worn edge within a third of a cell of streets.
- Light comes from the left, like that of the rendered buildings, and is smooth over the land.
  Hills cast soft shadows on land, worked out when the land changes. Objects in such a shadow are
  darker. Slow shadows of clouds pass over land, but not for players who want less motion.
- Materials are painted by `engine/prism/art`, like the present grass, and need no new tools.
- From zoom 1.2, stones, tufts, flowers, reeds and driftwood appear where they belong, and fade
  in over 0.3 of zoom. They depend on the cell alone, never on chance or time.

### Water

- The shoreline winds by up to 0.4 of a cell within the cells on both sides, so a cell stays
  water or land as far as rules and clicks go. Beside streets, zones and buildings it bends
  only toward the water.
- Beach where land is gentle, and rock where it is steep.
- Color goes from shallow to deep over 6 cells from the shore. The ground shows through shallows.
- Ripples glitter in the sun, waves run up the beach, and rivers flow downhill, with white water
  where they are steep.
- Players who ask their system for less motion, and a paused game, see still water.

### Speed

- On the 120 × 72 populated city, the median time to build and send a frame is at most half of that
  on the commit before, in the same browser on the same machine.
- On a 1024 × 1024 test map with 100,000 trees and 20,000 buildings, building and sending a frame
  takes at most 4 ms at any zoom, and turning the map at most 0.5 s.
- At most 400 MB of graphics memory on that map.
- 60 frames per second on a laptop with integrated graphics. The author has only a machine without
  a graphics card, so the owner is asked to check this one.
- Shaping land updates only the chunks it touches, within one frame.

### Proof

- Rust tests: for every cell and all four views, its middle, unless hidden, is picked as that cell; edges
  of neighbors meet; pads are level; the exaggeration stays within its limit; the same city gives
  the same land; drawing changes nothing in the city.
- Browser: before and after pictures of the populated city, and of Mountain Valley, at near
  and far zoom and in four views. The existing smokes pass, with their expectations changed only
  where the look was meant to change.
- `npm run verify` and `npm run prism:test`, or what replaces them if the TypeScript game is
  retired first ([#698](https://github.com/danielmartinez-maker/Civic-Foundry/pull/698)).

### Order of work

Each step ends with pictures for the owner.

1. The new renderer with today's look, so that any difference is a mistake.
2. Heights in the projection, and picking.
3. Raised ground, hiding, and draped streets, zones and layers.
4. Pads, sides and everything that stands or moves.
5. Materials, light and shadows.
6. Water and shores.
7. Mountain Valley and its place in the menu.
8. Far zoom, the small map, details up close, the 1024 test map, documentation.

Roadmap items: `ART-03` for terrain, `GFX-05` for water, `MOD-01` for the map, and
`GFX-01` and `GFX-02` for the renderer. All need an accepted claim before
work begins. `GFX-08` is held by someone else, so its screenshot baselines are not touched.

## Left to the builder

File layout, how shares and depth reach the shader, the painting itself, chunk sizes, and the
exact colors, within the look of [the asset bible](../../art/ASSET_BIBLE.md).
