# Maps, terrain and natural resources

Status: awaiting owner approval. Nothing here is built.

## Intent

The owner asked for "highly detailed and realistic terrain", then: "I envision what Cities
Skylines does, lots of maps with different resources and terrains", then: designed maps,
"but make it more ambitious". Players should pick a place, see at once that it is a real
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
- An empty 256 × 256 map opens in 0.4 s and 50 ticks take a few ms, but its save is 32.5 MB of
  JSON (4.3 MB at 120 × 72). Saves go to `localStorage`, which holds only a few MB.

## The whole program

Five stages. Each is playable and merged on its own, and gets its own design and approval
before it is built. Only stage 1 is specified here in full.

1. **Land that looks real.** Relief, blended ground, living water. Every city, also saved ones.
   And the first designed map, Mountain Valley, at today's size, to show it.
2. **Twelve large maps and a picker.** 256 × 256 cells (7.7 km a side, 7.6 times today's area).
   Landforms made by rules and then shaped by erosion, so that rivers cut valleys and coasts
   wind. Four climates: temperate, boreal, arid, tropical. A picker with a preview, a
   description and ratings for building space, water, resources and difficulty.
   Saves move to storage that holds large cities, and old saves still open.
3. **Land that matters.** Slopes change road costs and driving speed; bridges cross water and
   valleys; tunnels pass through ridges.
4. **Natural resources.** Ore, oil, fertile soil, timber, shown on a map layer. Mines, wells,
   farms and forestry supply factories in place of imports. Ore and oil run out. Soil and
   timber renew, unless overused or polluted.
5. **Make your own.** A random map with a seed to share, then an editor for maps.

The twelve maps: River Delta, Mountain Valley, Island Chain, Fjord, Dry Mesa, Lake Country,
Great Plains, Volcanic Coast, Canyon River, Highland Moor, Jungle Bay, Twin Rivers.

## Approaches

- **A. Designed maps (picked by the owner).** Rules and a fixed seed per map, tuned by hand.
  Fixed in number, but each is fair and has a character.
- **B. Random maps.** Endless, but often bland or unfair. Comes back in stage 5 on A's rules.
- **C. Real height data.** Real, but often awkward to play, and needs sourcing and licenses.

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

### Not in stage 1

Other new maps, the picker, larger maps, resources, slope rules, snow and other climates, bridges. No change to the
simulation, to the save format or to dependencies.

### The first map: Mountain Valley

The starting map falls only about 100 m over 3.6 km. Drawn well, it is a gentle tilt without
cliffs. It stays as it is, and a second choice in the menu shows what the new land can do.

- 120 × 72 cells of 30 m: a river through a flat valley floor, foothills, and a rocky ridge
  600 to 800 m above it with some slopes over 60 %. At least 45 % of the cells are buildable
  with a slope below 10 %.
- It is a terrain raster that ships with the game and opens as imported maps do today, so it
  needs no new generator preset or save format. It is made by a committed script or Rust tool
  with a fixed seed. It starts empty but for one road from the edge, with the starter funds.
- In stage 2 it is remade at full size. Cities begun on this one keep their land.

### What would make it a failure

Pretty land that hides the city, a wrong cell under the pointer, or a game that stutters.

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
  Hills cast no long shadows in this stage.
- Materials are painted by `engine/prism/art`, like the present grass, and need no new tools.
- From zoom 1.2, stones, tufts, flowers, reeds and driftwood appear where they belong, and fade
  in over 0.3 of zoom. They depend on the cell alone, never on chance or time.

### Water

- The shoreline winds by up to 0.4 of a cell within the cells on both sides, so a cell stays
  water or land as far as rules and clicks go. Beside streets, zones and buildings it bends
  only toward the water.
- Beach where land is gentle, and rock where it is steep.
- Color goes from shallow to deep over 6 cells from the shore. Ripples and foam move slowly.
- Players who ask their system for less motion, and a paused game, see still water.

### Speed

- Land is sent to the graphics card when it changes, not in each frame.
- On the 120 × 72 populated city, the median time to build and send a frame may rise by no more
  than 2 ms over the commit before, measured in the same browser on the same machine.
- A 256 × 256 plain map must open and turn in under 1.5 s, in preparation for stage 2.
- Shaping land redraws only the parts it touches.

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

1. Heights in the projection, and picking.
2. Raised ground, hiding, and draped streets, zones and layers.
3. Pads, banks and everything that stands or moves.
4. Materials and light.
5. Water and shores.
6. Mountain Valley and its place in the menu.
7. Details up close, speed, documentation.

Roadmap items: `ART-03` for terrain, `GFX-05` for water and `MOD-01` for the map. All need an accepted claim before
work begins. `GFX-08` is held by someone else, so its screenshot baselines are not touched.

## Left to the builder

File layout, how shares and depth reach the shader, the painting itself, chunk sizes, and the
exact colors, within the look of [the asset bible](../../art/ASSET_BIBLE.md).
