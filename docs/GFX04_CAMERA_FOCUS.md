# GFX-04: Map focus

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

Home recenters the map and Connections cycles outside-road gateways. Both use a
280 ms pan in normal-motion mode. The target ends at the current viewport
center if resized during the move, and the camera keeps its current zoom and quarter-turn.
Startup and loading still center the map immediately. With the operating
system's reduced-motion preference enabled, both commands center immediately.

Keyboard panning, zooming, rotating, pressing Escape, or pressing on the map
cancels an active focus move at its current position. Selecting another
destination starts from that same visible position. The animation is
presentation-only: it uses browser frame time, not simulation ticks, and
updates the existing retained container transform rather than terrain, zoning,
or object geometry. The simulation and save format are unchanged.

Verification:

- `node --experimental-strip-types --test tests/isometric-projection.test.ts`
  checks elapsed interpolation, exact centering and picking, retargeting,
  reduced motion and manual overrides.
- `npm run build:typescript && python tests/smoke/gfx04_camera_focus_smoke.py` checks real
  Chromium/WebGL at 1600×1000 and 1024×650, including viewport resize, unchanged
  retained rebuild counters, idle frame counts, and byte-identical save output.
  Optionally point `CIVIC_FOUNDRY_CHROMIUM` at a local Chromium executable.

Lighting and shadow improvements are outside this slice.
