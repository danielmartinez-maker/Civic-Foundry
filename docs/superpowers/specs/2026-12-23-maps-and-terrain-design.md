# A real 3D city on real land

Status: awaiting owner approval. The version the owner approved earlier on 2026-12-23 drew land in
the present flat pictures; it is in the history of this file. Mountain Valley (`MOD-01`) goes on as
approved, as it is the same in both.

## Intent

What the owner asked for, in order:

1. "highly detailed and realistic terrain"
2. "what Cities Skylines does, lots of maps with different resources and terrains"
3. designed maps, "but make it more ambitious"
4. "upgrade the engine and renderer so the XL maps become feasible"
5. "make the plan as ambitious as you can for my pc"

Everything else here is a proposal by the author of this document.

## The machine

An MSI Thin GF63 12VE: Core i7-12650H (10 cores, 16 threads), GeForce RTX 4050 Laptop with 6 GB at
45 W, 16 GB of RAM, Windows 11. The author assumes its 1920 × 1080 screen is used. All limits below
are for this machine, plugged in.

| Limit                | Aim                                                                |
| -------------------- | ------------------------------------------------------------------ |
| Frame rate           | 60 per second in a large city, and never under 45                  |
| Graphics memory      | 4.5 GB, as Windows and other programs need some of the 6           |
| Memory               | 8 GB for the whole game, as Windows needs its part of the 16       |
| Triangles in a frame | 8 million, and 8 million more for shadows                          |
| Threads              | One draws, one runs the page, and up to 10 simulate                |
| Heat                 | 60 frames per second as the default limit, and 30 when on battery  |

These are aims. The author's machine has no graphics card, so step 1 ends with a test on the
owner's laptop, and the aims are set again from what it shows.

## What exists (measured 2026-12-23)

- **Every building, plant, vehicle and person is a 3D model already.** `engine/prism/art` makes them
  in Rust, and Blender only takes pictures of them, which the game shows. There are 692 models with
  6.8 million triangles, not counting edges that Blender bevels. A house has about 17,000, a tower
  30,000, a car 600. Parts know their color, finish (brick, glass, metal) and dye. An earlier version
  of this document said that a free camera needs all art to be made again. That was wrong.
- One starting map, 120 × 72 cells of 30 m, with heights from 8.7 to 110.5 m and slopes under 5 %.
- Land is drawn flat, soils are random per cell, and there are no natural resources.
- Slopes trouble pedestrians and cyclists. They do not affect cars or what roads cost.
- The Windows app is Electron. The simulation runs on one thread, that of the page.
- WebGPU works in the version of Chromium that tests use, on a processor instead of a graphics
  card. So pictures can be tested without one, but speed cannot.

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

Seven stages. Each is playable and merged on its own, and gets its own design and approval. Stage 1
is specified below.

1. **Real 3D.** A new renderer, a camera that goes anywhere from the sky to the pavement, all models
   in 3D, real land and water, sun, shadows, and day and night. With Mountain Valley.
2. **The XL engine.** Maps of 1024 × 1024 cells: 31 km a side, 944 km², 121 times today's area. The
   simulation runs as a native program beside the page and uses the cores of the processor.
3. **Twenty maps and a picker.** Three sizes, five climates, land shaped by erosion.
4. **Land that matters.** Slopes change costs and speed. Bridges, tunnels, cuttings, embankments,
   retaining walls and dams.
5. **Natural resources.** Ore, coal, oil, gas, stone, fertile soil, timber and fish, with mines,
   wells, quarries, farms, forestry and harbors that supply distinct chains of factories.
6. **A living world.** Seasons, snow that settles, rain on wet streets, fog, storms, and floods that
   run over the land as the simulation has them. Sound that follows the camera.
7. **Make your own.** Random maps with a seed, an editor, maps as files, and a photo mode.

The twenty maps: River Delta, Mountain Valley, Island Chain, Fjord, Dry Mesa, Lake Country, Great
Plains, Volcanic Coast, Canyon River, Highland Moor, Jungle Bay, Twin Rivers, Glacier Pass, Salt
Flats, Barrier Islands, Karst Hills, Crater Lake, Northern Archipelago, Oasis and Grand Estuary.

### What stage 2 must reach on this laptop

- A city of 512 × 512 cells with a mean tick of at most 30 ms and no tick that delays a frame. Today
  one of 320 × 320 takes 169 ms or more.
- The same results tick for tick, whatever the number of threads, and in the browser too.
- A 1024 × 1024 map opens in at most 4 s, and saves in the background into at most 60 MB. Older saves
  still open. Rule 1 of [the save format](../../SAVE_FORMAT.md#when-the-save-format-may-go-up)
  requires a new format, as the meaning of saved fields changes.
- If 1024 cannot be met, 512 × 512 ships as the largest and the owner is told why. If there is room to
  spare, 2048 × 2048 (61 km a side) is tried.

## Approaches

**Maps:** designed ones, picked by the owner over random maps and real height data.

**Picture:**

- **Real 3D from the models that exist (recommended).** A free camera, true shadows, reflections and
  night lights, and buildings that stand properly on slopes. The largest step, and it takes the place
  of the drawing code of today.
- **Raised land under the present pictures.** What was approved before. Less work, and it runs on
  weaker machines, but four fixed views, light painted in, and a graphics card that does little.
- **An engine such as Unreal, Unity or Bevy.** Many effects at once, but the panels, the page and the
  tests would be made again, and the first two would need the game moved out of Rust.

**How the graphics card is reached:**

- **The `wgpu` library in Rust, through WebGPU in the Windows app (recommended).** Modern, with
  programs on the card that choose what to draw. The page and panels stay. The same code can later
  run in a native window.
- **A native window with Direct3D 12 now.** Would add hardware ray tracing and DLSS, which WebGPU
  does not have, but all panels and forms would be made again first. Can follow later.
- **WebGL 2.** Cannot choose on the card what to draw, which 3D cities of this size need.

**The simulation in stage 2:** a native program that the Windows app starts, over threads in
WebAssembly, which need an unstable Rust compiler and have at most 4 GB.

## Stage 1: real 3D

### Goals

- The player flies from a view of the whole map down to a street, turns and tilts freely, and always
  knows where they are.
- Land looks like land: ridges, gullies, cliffs, meadows, wet banks, beaches.
- The city has the light of a real place at each hour.
- Clicks, tools, layers, panels, saves and rules work as before.

### Not in stage 1

Larger maps for players, new rules, resources, weather and seasons. No change to the simulation or the
save format. New models are not needed, though some get simpler versions for far away.

### What would make it a failure

A stuttering laptop, a view that hides the city or loses the player, or a city that looks worse than
the rendered pictures of today.

### Camera

- Turns freely, tilts from 12° above the ground to straight down, and goes from 2 m above a street to
  the whole map. The wheel moves toward the pointer. Q and E still turn by a quarter, with a glide.
- Starts at the angle and size of today, so the game feels familiar.
- Never goes below the land or into a building. Home brings the view back. A small map shows where
  the player is.
- Follows a car, bus or person when the player asks.
- Glides stop at once for players who want less motion.

### Land

- Heights are true to scale, with an exaggeration from 1 to 2, by default 1.5, in the settings. The
  scale is fixed when a city opens.
- Cells hold the heights that rules use. Between them, the picture adds gullies, ledges and
  roughness down to 1 m, which follow slope and water, and never move a cell by more than 1 m or
  change what is flat, built or wet. The same city always looks the same.
- Triangles are 1 m wide nearby and wider far away, without gaps or jumps.
- Buildings stand on level pads with banks or retaining walls. Streets are smoothed into the land.
- Materials: meadow, lawn, dry scrub, forest floor, reedy wetland, sand, gravel, clay, peat, rock and
  cliff. Height, slope, water and smooth noise decide where they lie; soils and plants only bias
  that, as they are random per cell. Each has color, relief and gloss, blends into the next, and
  does not repeat visibly from above. The Inspector still reports the exact soil of a cell.
- Grass, reeds, flowers and stones stand on the ground within 150 m and bend in the wind.

### Water

- Shores wind by up to 0.4 of a cell, and stay clear of what is built. Rules and clicks follow cells.
- Depth, a visible bed, waves that run up the beach, foam, rivers that flow downhill with white water
  where steep, and reflections of the sky, land and buildings.
- Still while the game is paused, and for players who want less motion.

### City

- All models in real 3D, with the same choice of designs and dyes as today, so a city is recognized.
- Materials by finish: brick with courses, siding, metal, glass that reflects the sky, and water.
- Four versions of each model for growing distance, made by a tool in Rust. Far away, trees and
  buildings are pictures from several sides, and farther still blocks.
- Vehicles have wheels that turn and lights that shine. People walk with moving limbs.
- Building sites, cranes, scaffolds and short scenes work as today.

### Light

- Sun and moon follow the clock of the city, with an "always day" setting. Shadows are sharp nearby
  and soft far away, also from hills and clouds.
- Sky with real scattering, haze over distance, and soft shade in corners.
- At night, windows, street lamps, signals and vehicles give light. Thousands may shine at once.
- Exposure adapts softly. Colors stay readable: a layer or a selected cell looks the same at any hour.

### Settings

- Low, Medium, High and Ultra. The game measures the machine at first start and picks one. On this
  laptop, High is the aim.
- The picture is drawn at a lower resolution and sharpened when frames take too long, down to 67 %.
  Text and panels always stay sharp.
- The Windows app asks for the RTX 4050 and not the graphics of the processor, and says which it got.

### Machines without WebGPU

They keep the flat map of today, which gets no new looks. When 3D has shipped for a while, the owner
decides whether it goes.

### Order of work

Each step ends with pictures. Steps 1, 4 and 8 also end with a Windows build for the owner to try.

1. **Proof on the laptop.** The renderer, free camera, raw land of Mountain Valley and 5,000 buildings
   in 3D with shadows. A built-in test flies a fixed route for a minute and writes a report with frame
   times and memory. The owner runs it, and the aims are confirmed or changed before more is built.
2. All models, their simpler versions, dyes and finishes. Looks are compared with the pictures of
   today, side by side.
3. The whole city: streets, lots, vehicles, people, sites, signals, and clicks, tools and layers.
4. Land: fine relief, pads, materials and shadows. From here the 3D map is the default in Windows.
5. Water and shores.
6. Sky, day and night, and lights.
7. Grass, stones, reeds, wind, and following a car or person.
8. Settings, small map, far views of 1024 × 1024 cells, documentation.

### Proof

- Rust tests: what is picked at a pixel is what is seen there, for cameras all around; land has no
  gaps; pads are level; fine relief stays within its limits; the same city gives the same picture;
  drawing changes nothing in the city; all 692 models keep their size in each version.
- Browser: the smokes of today, and pictures from fixed cameras, on the processor.
- Speed: the report of the built-in test from the owner's laptop, in the pull requests of steps 1, 4
  and 8.

### What it needs

- A decision record that takes the place of [ADR 0002](../../adr/0002-desktop-gpu-runtime.md) and
  [ADR 0004](../../adr/0004-rust-game.md) as far as they name WebGL.
- New Rust libraries: `wgpu`, and `glam` for matrices. No others without asking.
- The map-drawing files, which the ART-01 claim (38931) holds. A new crate, `engine/prism/view`,
  keeps most of this apart from them.
- Claims for `GFX-01`, `GFX-02`, `GFX-04`, `GFX-05` and `ART-03`.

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
