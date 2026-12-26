# ADR 0006: A Real 3D View with WebGPU

- Status: Accepted
- Date: 2026-12-24
- Supersedes: nothing yet. [ADR 0002](0002-desktop-gpu-runtime.md) and [ADR 0004](0004-rust-game.md) still hold for the map that players use, which draws with WebGL 2.

## Context

The map shows pictures of models, drawn from four sides. The camera cannot tilt or turn freely, hills hide nothing, and shadows cannot follow the hour. The owner wants cities in real 3D on large, hilly maps, and approved a view of its own as the first step.

## Decision

- Two new crates: `prism-models` turns the models of `prism-art` into triangles, and `prism-view` draws a city with them. Both only read the city, like `game` and `web`.
- `prism-view` draws with WebGPU through `wgpu`, and calculates with `glam`. Only these two libraries are added. The `webgpu` backend is the only one in use.
- Models are made while the page runs, and only those that a city needs. No file with models ships, so pictures and models cannot differ.
- A button in the game changes between the flat map and 3D. Both show the same city with the same tools, panels and rules. `web/src/solid.rs` connects them: the pointer and the keys stay with the flat map's canvas, and only the way from a point to a cell and the camera differ. The flat map stays the default. Layers show on both: `game/src/scene/charts.rs` decides colors, lines and symbols once, and `view/src/overlay.rs` lays them on the ground. Cells with a value color what stands on them, lines show faintly behind buildings, and a layer always has the light of day.
- Vehicles move between ticks on the same lanes and curves as on the flat map (`game/src/scene/rides.rs`). `view/src/traffic.rs` keeps where each came from, which only the picture knows. Buses need some ticks there to reach a stop beside the street, where the city puts them at once.
- The land goes on around the map up to the horizon. `view/src/beyond.rs` makes it from the map: near the edge it repeats the ground, rivers and forests in a bent mirror, and farther away it turns to hills. Only the picture knows it, and it is made again only when the edge of the map changes. Streets that leave the map lead straight on. A thin line marks the edge, more clearly while the player builds.
- Streets on water are bridges with decks above the river, which runs on below them. Decks rise as a smooth line between the banks, at least a little above the water, and everything that stands, drives, is painted or clicked there uses `Land::floor` or `Land::top`. Their form follows from the streets alone, so that the simulation has only one kind of road. All bridges are one list of triangles, which is made again with the ground.
- Water mirrors the sky, clouds and the ground. For that, the card gets the heights of the map as a picture, and each point of the water looks along its mirrored view for hills. Trees show only as a dark band, and buildings not at all, because drawing the city twice would cost too much. Rivers are drawn with round bends; which cells are water does not change.
- Grass is only in the picture. `view/src/grass.rs` picks the cells within 10 cells of the camera where grass can grow and how many tufts each has, and the shader makes the blades from the number of a corner, so that no list of blades exists. Streets, water, rock, lots and the floors under benches have none. Fewer and wider blades are drawn farther away, until only the color of the ground is left. Stones on banks, cracks in asphalt and the like are painted. Ground from 14 cells away is painted by a second version of the same shader without these details, because the check whether they can be seen already took time everywhere.
- The sun and the moon have ways of their own and each gives light only while it is above the horizon. Shadows of clouds, waves and stars are only in the picture, like vehicles between ticks.
- `npm run build:view` puts the view also on a page of its own, `dist/view/`, to look at saves and speed. `npm run build` and the Windows app leave that page out.
- What stands where, what is in view and where the camera is are worked out without a graphics card, so that ordinary tests cover them.

## Consequences

- The view needs WebGPU, which current Chrome, Edge and Electron have. Elsewhere the page and the game say so, and the game goes on with the flat map. There is no second way to draw it.
- A new design in `prism-art` appears in 3D without more work. It must have a front, and a place that `prism-view` can work out from the city.
- Until the view can do all that the map can, both exist. Replacing the map needs its own decision, which would supersede the parts of ADR 0002 and 0004 on WebGL.
- The Windows app always asks for the faster graphics card of a laptop, also for the flat map, because Chromium on Windows does not choose it when only 3D asks. That takes more power.
- CI draws with an emulated graphics card. It shows that pictures are right, not that they are fast.
