# ART-01 / 44024: Blender art in the existing city renderer

This slice changes presentation only. It does not add transport modes, alter authoritative routes, change the simulation clock, or change save data.

## Active atlas coverage

| Atlas | Imported Blender material | Live slots |
| --- | --- | ---: |
| Vehicles | 20 private car bodies across the two current private family buckets, plus real van, truck, bus, BRT and tram meshes in four fictional operator liveries | 320 |
| Roads | Mesh-derived interior crack seals, patches and drain details on the four rendered road classes; 16 masks each, three styles per mask | 192 |
| Buildings | Five district models mapped to their nearest existing housing or commercial type, two styles each | 10 |

All frames keep the current frame rectangles, base scale and anchors. Vehicle quarter mapping is east/south/west/north → 0/3/2/1. Sedan and SUV remain art categories, not new authoritative private ownership/price classes. Freight uses originating firm or gateway ID to select a stable fictional vehicle look; surface transit uses existing line ID. Those IDs are visual seeds. No actual carrier assignment is inferred.

Art source comes from `Civic_Foundry_Civilian_Fleet_640.zip` (SHA-256 `5dfcc21117144ffca28b753bc37c82af93130bf21bf705bfc60213696744bf4e`), the commercial 20-per-type libraries, `Civic_Foundry_Roads_1980_Blender_Assets.zip` and `CF_District_Life_320_Blender_Assets.zip`. All meshes, liveries and props in these packs are original fictional project art. Textual, inspectable coverage manifests in `tools/` identify source captures per view. The build emits PNGs from SVG coverage, and never loads Blender project files or remote artwork at runtime.

## Motion

The game still advances at its existing simulation tick interval. The WebGL vehicle presentation now samples intervening positions at 60 Hz against the same interval. Initial departure and queued braking use normalized travel curves sampled from the authored Sedan driving clips. Endpoints are the actual authoritative positions. Holding the previous sampled phase avoids extra sprite writes when display refresh exceeds the animation rate. Paused, reduced-motion and discontinuous snapshots snap instead of blending across the scene. Heading selection, speed, queued status, routing and replay remain owned by the existing engine. The numeric profile is derived from Blender, not an import of the original scene’s arbitrary demonstration route.

In-game visibility is still limited to modes with existing world draw commands. Metro remains below ground. Ferry, commuter-rail, aviation, mounted scooters, and pedestrian Blender clips are not inserted as fictional game agents where the live simulation does not provide suitable placements. Full scene playback and 60 fps authoring versions remain available as source. The 60 Hz visual sampling is not a claim about every GPU sustaining that display rate.

## Regeneration and checks

- Commercial four-view frames: `tools/blender_runtime_vehicle_renders.py` against Cargo and Passenger Equipment scenes.
- Civilian four-view frames: delivered `Game_Resolution` folders. Convert both inputs with `tools/blender_transport_projection.py`.
- Pavement mesh overlays: `tools/blender_road_projection.py` against verified road collections.
- District views: `tools/blender_runtime_building_renders.py` and `tools/blender_building_projection.py`.
- Motion curves: `tools/blender_runtime_motion.py` on the editable Civilian Driving scene.
- Normal CI: focused presentation/atlas tests, `npm run verify:fast`, `npm run assets:check`, production build, and Chromium map/atlas smokes.
