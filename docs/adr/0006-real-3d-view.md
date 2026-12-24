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
- `npm run build:view` puts the view on a page of its own, `dist/view/`. `npm run build` and the Windows app leave it out.
- What stands where, what is in view and where the camera is are worked out without a graphics card, so that ordinary tests cover them.

## Consequences

- The view needs WebGPU, which current Chrome, Edge and Electron have. Elsewhere the page says so. There is no second way to draw it.
- A new design in `prism-art` appears in 3D without more work. It must have a front, and a place that `prism-view` can work out from the city.
- Until the view can do all that the map can, both exist. Replacing the map needs its own decision, which would supersede the parts of ADR 0002 and 0004 on WebGL.
- CI draws with an emulated graphics card. It shows that pictures are right, not that they are fast.
