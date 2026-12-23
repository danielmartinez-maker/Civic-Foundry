# Civic Foundry Isometric Asset Bible

## Scope

This document is the production contract for Civic Foundry world art beginning with **Isometric Pass A**. It governs raster world assets, their source art, atlas layout, camera compatibility, scale, lighting, naming, transparency, deterministic variant selection, and QA.

The authoritative simulation remains grid-based and deterministic. Art communicates simulation state; it does not create gameplay state.

## Projection

- Projection: fixed **2:1 isometric**.
- Logical gameplay tile at zoom 1: **64×32 px**.
- Ground source-art tile: **128×64 px**.
- Authoritative building footprint in V7: **1 simulation cell**.
- Camera orientations: **0, 1, 2, 3 quarter turns**.
- World coordinates are rotated before projection. Whole-canvas bitmap rotation is prohibited.
- `IsometricCamera` is the single source of truth for world→canvas, canvas→cell, tile centers, tile polygons, pan, zoom, and camera rotation.
- `worldToCanvas()` returns the **center of the authoritative cell diamond**.

## Scale

At source resolution:

- Ground tile: 128×64 px.
- Building floor rhythm: approximately 20–24 source px before high-rise compression.
- Passenger vehicles: approximately 28–34 source px long.
- Buses/trucks: approximately 34–48 source px long.
- Incidental pedestrians, when introduced later: approximately 8–12 source px tall.
- Mature street trees: approximately 32–50 source px tall.

At zoom 1, source world art is displayed at approximately 50% scale. Sprite overhang is visual only and never expands the V7 gameplay footprint.

## Camera and interaction

- Supported zoom range: **0.45×–2.5×**.
- Zoom remains cursor-centered.
- Pan is screen-space translation only.
- Picking uses inverse isometric projection plus diamond containment.
- Player tools target authoritative simulation cells, never visible sprite pixels.
- Road dragging remains the existing authoritative Manhattan path.

## Lighting

Use one shared daylight setup:

- Sun direction: upper-left / northwest in screen space.
- Cast shadows: lower-right / southeast.
- Shadow edges: moderately soft.
- Ambient occlusion: restrained.
- No asset family may introduce a conflicting sun direction.

Night variants may be added later but must preserve the same material and geometric identity.

## Geographic baseline

Pass A uses a restrained **general North American metropolitan** visual language:

- wood/siding detached housing;
- brick and masonry urban residential forms;
- postwar and contemporary multifamily buildings;
- contemporary mid-rise infill;
- masonry and curtain-wall commercial buildings;
- tilt-up/metal warehouses and logistics buildings;
- steel/concrete industrial plants;
- familiar North American road markings;
- recognizable but fictional civic and utility architecture.

Regional packs may be added later. They must form coherent clusters rather than random single-building style changes.

## Materials

Preferred simplified materials:

- brick;
- concrete;
- glass;
- painted metal;
- asphalt;
- stone;
- wood/siding;
- roof membrane;
- vegetation.

Material texture must remain subordinate to silhouette and simulation readability. Avoid microscopic noise, moiré-producing window grids, and high-frequency facade detail that disappears at normal zoom.

## Windows

- Use grouped facade rhythms.
- Towers may use stronger facade bands and grouped glazing.
- Avoid hundreds of individually emphasized panes.
- Window patterns must remain coherent when sprites are reduced to normal gameplay scale.

## Color system

Current Pass A guidance is encoded by `PASS_A_ART_BIBLE` in `src/rendering/assets/PassAAssetManifest.ts`.

Core philosophy:

- terrain: muted / low contrast;
- architecture: moderate saturation;
- infrastructure: darker and visually stable;
- overlays/status information: higher informational contrast.

Reference values in Pass A include grass `#7f956e`, forest ground `#647d59`, rock `#7d7f7d`, water `#5f88a4`, asphalt `#3f454a`, sidewalk `#b9b1a5`, lane white `#e3e0d5`, and lane yellow `#d9be69`.

## Wealth and condition

When later passes add wealth/condition states, communicate them through:

- material quality;
- maintenance;
- facade complexity;
- landscaping;
- parking treatment;
- setbacks and public realm quality.

Do not represent lower-value districts as generalized ruin. Do not use random hue shifts as the primary wealth or condition signal.

## Signage and originality

- Fictional/generic signage only.
- No real brand logos.
- No copied city-simulator assets.
- No identifiable copyrighted landmark recreation.
- No generated tiny text intended to be readable.
- Avoid distinctive proprietary UI/icon silhouettes.

All Pass A world geometry that is not listed under Rendered sheets is generated from source-controlled original vector instructions in `tools/isometric_art.py` and rasterized into runtime atlases.

## Transparency

World sprites require:

- transparent background outside intended geometry;
- clean alpha edges;
- no white halo;
- no checkerboard baked into art;
- no exterior UI border.

Ground tiles use transparent pixels outside the isometric diamond where applicable.

## Atlas pipeline

Source contracts live in:

- `assets/source/terrain.svg`
- `assets/source/roads.svg`
- `assets/source/utilities.svg` (only signals, stops and crashes are shown)
- `assets/source/vehicles.svg`

Rendered sheets took the place of `buildings.svg`, `construction.svg`, `civic.svg`
and `vegetation.svg`. Their contracts are still checked, but builds leave them out.

The checked-in SVG files define sheet dimensions/contracts. Original vector geometry is generated deterministically by `tools/isometric_art.py`. `tools/render_isometric_atlases.py` validates the contracts and uses Playwright/Chromium to rasterize exact-size PNG atlases into:

`dist/assets/atlases/`

### Automated atlas validation

Run `npm run assets:check` before accepting source-art or atlas-layout changes. The checker is part of the production build and CI acceptance suite; it performs no rasterization and requires no Chromium.

It parses the checked-in SVG contracts as XML and rejects malformed documents, missing or incorrect view boxes, unexpected sheet dimensions, remote or embedded linked resources, active SVG elements, DTDs and entity declarations. It also renders each deterministic procedural sheet in memory and verifies the exact expected frame count, row-major slot ordering, the translated shared diamond clip for terrain, and a separate pixel-aligned rectangular clip for every frame in the other sheets. Failed checks stop the asset build before any PNG output is written.

At runtime, `validateAssetManifest` checks finite integral sheet dimensions, local PNG paths, positive integral source rectangles and footprint cells, in-bounds sprite anchors, unique asset IDs and non-overlapping atlas frames. Invalid atlas descriptors are excluded from preload, and invalid sprite entries fall back with diagnostics instead of being presented as valid art. Frames may touch at edges but may not overlap. The validator uses no simulation state and cannot change simulation results.

Negative regressions are covered in `tests/isometric-assets.test.ts` and `tests/asset_policy.test.ts`; `npm run verify:fast` runs those tests, and `npm run assets:check` validates every generated sheet on the actual source set. Generated PNG atlases remain excluded from source control.

Runtime atlas images are generated build outputs and are not authoritative source art.

To rasterize with a specific Chromium binary (for example a preinstalled browser in CI or a cloud container), set `CIVIC_FOUNDRY_CHROMIUM` to its path before running `npm run assets:build` or `npm run build`.

### Rendered sheets

All buildings, construction sites, services, utilities and depots, local and
collector streets, grass, forest, plants, street furniture, places to play and
private cars come from Blender. Their sheets
are in `assets/rendered/`, which is the only place in the repository for images,
and the build copies them. Models, colors and layouts are Rust code in
`engine/prism/art`; `engine/prism/art/blender.py` only hands them to Blender.

| Sheet                      | Slot size | Anchor | Scale at zoom 1 |
| -------------------------- | --------- | ------ | --------------- |
| Ground, streets, lots      | 198×102   | 99,51  | 1/3             |
| Homes, shops               | 192×192   | 96,138 | 1/3             |
| Midrise, workshops, public | 192×228   | 96,174 | 1/3             |
| Factories                  | 192×276   | 96,222 | 1/3             |
| Towers, offices, sites     | 192×336   | 96,282 | 1/3             |
| Yards                      | 198×102   | 99,51  | 1/3             |
| Flora                      | 144×192   | 72,156 | 1/3             |
| Cars                       | 120×96    | 60,64  | 1/3             |
| Shadows                    | 144×72    | 51,45  | 2/3             |
| Shades                     | 222×84    | 51,54  | 2/3             |

- Buildings have four pictures from true angles and face the street beside them.
- Gardens and shadows are separate and lie under everything that stands.
- Homes and shops have ten styles, other buildings and sites five, and public
  facilities two. Even and odd styles of a large building have different forms.
  Those of the same form share its yard and shadow (Yards, Shades).
- Construction sites have one picture for all sides, so that the hoist that the
  game draws hangs on the jib.
- The sun is at the left. Level ground keeps the color it was given, so painted
  streets and rendered gardens meet without a seam.
- `Sheet` in `engine/prism/game/src/scene/art.rs` and `RENDERED_SHEETS` in
  `PassAAssetManifest.ts` hold the same table, and `npm run prism:test` compares
  them. A sheet must stay below 5 MB.

### One scale

A cell is 16 meters wide: 0.0625 cells per meter on the ground and upward. Houses and
streets follow that, and all else follows them.

| Thing               | Size in cells       | In meters |
| ------------------- | ------------------- | --------- |
| Person in the game  | 0.12 to 0.13 high   | 2         |
| Door                | at least as high    | over 2    |
| Floor of a building | 0.12 to 0.16 high   | 2 to 2.6  |
| Private car         | 0.18 to 0.29 long   | 3 to 4.6  |
| Asphalt of a street | 0.55 and 0.68 wide  | 9 and 11  |
| Container           | 0.19 × 0.09 × 0.086 | 3 long    |
| Tree                | 0.26 to 0.74 high   | 4 to 12   |
| Stop sign           | 0.19 high           | 3         |
| Traffic light       | 0.28 high           | 4.5       |

- People are a little too large, or nobody would find them. Floors, trucks and containers
  are a little too small, so that towers and yards fit their cell.
- Models of large buildings are lower than they should be. `raised` in
  `engine/prism/art/src/job.rs` makes their floors and doors higher, while cars,
  containers and tables in their yards keep their size.
- Vehicles, people and street furniture are rendered larger than they are drawn. `VEHICLE`
  and `PERSON` in `engine/prism/game/src/scene/extras.rs` and `kit_size` in `look.rs` say
  how large they are on the map of the Rust game.
- A test in `engine/prism/art` measures all models: people fit through every door, and cars
  fit their lane and are the same size in yards as on streets.

### Sheets that only the Rust game has

The names of these sheets start with "more", or are Traffic, Fleet and People. The TypeScript
reference does not have them, and what the reference draws stays as it was.

| Sheet                                 | Slot size | What is on it                                                                               |
| ------------------------------------- | --------- | ------------------------------------------------------------------------------------------- |
| More homes, shops, midrise, and so on | as above  | More designs of each kind of building, with their own lots and shades                       |
| Traffic                               | 102×78    | Private cars of several bodies, in 16 directions                                            |
| Fleet                                 | 174×126   | Service vehicles, trucks and buses, in 16 directions                                        |
| People                                | 54×54     | People who walk, cycle, carry, hammer and drill, in 8 directions, with 8 pictures of a step |
| Names that end in "dyes"              | half size | Which parts of a picture take which of three dyes. Traffic and people have the full size    |

- A dye keeps how light a part is and gives it another color. `game/src/scene/look.rs` picks
  dyes from the name of what stands there, so a city looks the same after it is loaded.
- `game/src/scene/heights.txt` says how high each picture is, for buildings that grow and for
  scaffolds. `--heights` writes it. Run that after every change of models.
- `--only-dyes` makes the marks of sheets again and leaves their pictures as they are.
- Variety is counted by a test: every kind of building, plant, car and person must come in at
  least 15 times as many looks as the reference has.

To make them again, install Blender's Python package (`pip install bpy`, version
5.2) and run this from `engine/prism`. Name sheets at the end to make only those.

```sh
cargo run --release -p prism-art -- --python <path to that Python>
```

### Sprite cells

| Family                  | Slot size | Anchor (cell-diamond centre) |
| ----------------------- | --------- | ---------------------------- |
| Terrain / road tiles    | 128×64    | 64,32                        |
| Signals, stops, crashes | 128×192   | 64,160                       |
| Vehicles                | 80×64     | 40,43                        |

Every sprite is clipped to its slot so cast shadows never bleed into a neighbouring atlas region.

### Generator toolkit

`tools/isometric_art.py` draws every sprite from shared, lit 3D primitives projected into the 2:1 contract (world +x → screen down-right, +y → down-left):

- `Canvas.box` — tops brightest, +y (south-west) faces lit, +x (south-east) faces shaded;
- `gable_x`, `gable_y`, `hip`, `flat_roof` — roof forms;
- `cylinder` — tanks, silos, stacks and towers with banding;
- `windows`, `ribbons`, `curtain`, `awning`, `door` — grouped facade rhythms;
- `shadow` — soft south-east cast shadows;
- `draw_tree`, `draw_shrub`, `draw_vehicle` — shared site furniture reused inside building lots.

Detail is added once in the shared primitives so every sprite picks it up consistently:

- facade materials inferred from wall colour (`MATERIALS`): brick courses, lap siding with corner boards, coursed stone/block, precast panel joints, stucco, plus light weathering streaks;
- base ambient occlusion and a lit rim on top edges of every box;
- framed windows with glass gradients, mullions, transoms, sills, a sky reflection and a few lit rooms;
- shingle/seam courses on pitched roofs, membrane seams, vents and skylights on flat roofs;
- textured ground (`SURFACES`): mown lawn stripes and tufts, paving joints, oil-stained cracked asphalt, gravel and dirt;
- street furniture (`_dress`): mailboxes, AC units, hedges, hydrants, benches, planters, bike racks, bollards, dumpsters, barrels and pallets;
- head/tail lights on vehicles, leaf texture on trees, and patches, manholes and storm drains on roads.

Building variants differ by massing, roof form, materials and site treatment (lawns, parking, yards, plazas), not only by colour. All randomness is seeded, so builds are byte-for-byte reproducible.

## Manifest contract

`src/rendering/assets/PassAAssetManifest.ts` is authoritative for presentation metadata only.

Each entry supplies:

- `assetId`;
- stable `variantKey`;
- `atlasId`;
- source rectangle;
- footprint;
- anchor;
- category/subcategory;
- zone/intensity where relevant;
- construction stage where relevant;
- orientation;
- weight;
- optional tags/forward-compatible presentation metadata.

Manifest metadata must never change capacity, rent, cost, speed, service coverage, employment, demand, zoning legality, or any simulation outcome.

## Variant identity

Persistent visual variation is deterministic.

- Select a stable `variantKey` from stable entity/cell identity.
- Camera orientation is **excluded** from the variant-family selection key.
- Resolve the orientation frame only after `variantKey` selection.
- Rotating the camera may change the viewed orientation frame; it must not turn a building or vehicle into a different authored design.
- Browser `Math.random()` is prohibited for persistent world-art selection.

## Roads

Current classes:

- local;
- collector;
- arterial.

Each class owns all 16 four-bit cardinal connectivity masks. Mask bits represent north/east/south/west topology. Camera rotation rotates the presentation mask only; it never changes authoritative road connectivity.

Approximate carriageway occupancy of the source diamond:

- local: 55%;
- collector: 68%;
- arterial: 82%.

Curbs, sidewalks and markings must not imply a connection that does not exist in the mask.

The Rust game also knows what kind of road is on each side. Its `avenues` sheet, painted by `prism-art`, has arterials with two lanes each way, a planted median, stop lines and crossings. Arterials and collectors narrow where a smaller road joins them. Median trees and the choice of lane are presentation only; the reference shows neither.

## Water and rock

The `nature` sheet of the Rust game, painted by `prism-art`, has water and rock for all 47 ways in which the eight cells around one can differ, in four styles each. Beaches, foam and shallows lie inside the water cell, and rock ends inside its own cell, both on top of a grass tile. Waves and swell meet at the edges of cells, so these tiles are never mirrored. They do not show which cells are buildable or how deep the water is.

## Building families

Pass A provides at least three materially distinct variants for each current zone × intensity combination:

- residential low / medium / high;
- commercial low / medium / high;
- industrial low / medium / high.

Variation must come from architectural form, roofline, facade rhythm and site treatment rather than color substitution alone.

## Construction

Construction art is derived from existing authoritative construction timing.

Presentation stages:

1. `site` — 0–15%;
2. `foundation` — 15–35%;
3. `structure` — 35–70%;
4. `facade` — 70–100%;
5. `complete` — occupied building art.

These stages are presentation-only and are never persisted as new simulation state.

## Vehicles

Pass A vehicle families include private cars/SUVs, delivery/box/freight trucks, bus/BRT/tram, fire, police, ambulance and garbage vehicles.

- Four orientation frames are provided for each vehicle family.
- Orientation follows actual world travel delta after camera rotation.
- Vehicle design selection remains stable by vehicle identity.
- Underground metro remains route/station representation rather than a surface vehicle sprite.

## Performance rules

- Load each atlas once, when the map first needs a picture of it.
- Redraw only the layers that wait for a new atlas, and once for all that load together.
- Never construct images per frame.
- Cache manifest indexes and queries.
- Use atlas regions instead of one network request per sprite.
- Cull off-screen ground/object sprites conservatively.
- Avoid per-frame full-manifest scans per entity.
- Draw order must be deterministic.
- Rendering must never affect simulation tick order or RNG consumption.

## Fallback behavior

Asset failure must not crash the city loop.

- Missing entry: diagnostic fallback.
- Invalid manifest entry: diagnostic fallback.
- Failed atlas: diagnostic fallback.
- Normal asynchronous atlas loading: what was there stays until the picture is ready, and new objects appear with it. It is **not** recorded as an error.
- Missing asymmetric orientation: fallback unless the asset is explicitly symmetric.

Fallback primitives are resilience/debugging only and are not acceptable substitutes for required Tier 1 production coverage.

## QA checklist

Every world-art production batch must verify:

- 2:1 projection consistency;
- correct source dimensions;
- clean alpha;
- correct anchor;
- correct gameplay footprint;
- shared scale;
- shared lighting direction;
- normal-zoom readability;
- zoomed-out readability;
- no malformed geometry;
- no proprietary logos/text;
- no unwanted generated text;
- no obvious repetition every few parcels;
- compatibility across all four camera orientations;
- no simulation-state changes introduced by presentation code.

## Pass A source of truth

Detailed approved design:

`docs/superpowers/specs/2026-08-24-isometric-tier1-asset-pass-a-design.md`

Implementation plan:

`docs/superpowers/plans/2026-08-24-isometric-tier1-asset-pass-a.md`

### ART-01 municipal fleet authored in Blender

Zonko modeled the fictional ambulance, patrol sedan and refuse truck for Civic Foundry. The editable Field Realism source uses original meshes and procedural materials, without stock models, external textures, dealership marks or asset downloads. The full-scale perspective renders are review material. The game consumes only the orthographic projection of the actual source meshes; authoritative simulation, picking and saves do not change.

The three vehicle families use baked source for styles 0, 4 and 8; all remaining vehicle looks keep their existing art. Four heading views retain existing slots, anchors and alpha clipping. Stylings 4 and 8 adjust proportions and tone around the fixed pivot. The runtime heading order east/south/west/north maps to Blender quarter-turns 0/3/2/1. The Blender sprite origin (64,70) maps to (40,43) in the 80×64 art slot. Meshes and PNGs are not tracked or loaded in the game; `tools/blender_fleet_paths.json` holds the checked local path coverage and source-frame SHA-256 values. The atlas builder uses only those paths and the existing slot layout.

To regenerate, set `CF_FLEET_OUT` to the same writable scratch folder in both Blender calls. `CF_BUILD_ONLY=1 blender -b --python tools/blender_municipal_fleet.py` builds the complete editable source and exports. `blender -b --python tools/blender_fleet_sprites.py` writes the twelve transparent frames there. Run `python3 tools/blender_fleet_projection.py <scratch>/sprite_candidates tools/blender_fleet_paths.json`, then `npm run format`, `npm run assets:check`, `npm run build` and `npm run test:smoke:portable`. Blender and Pillow are only needed to rebake source art, not to read the checked-in projection.

### PUB-01 pocket recreation scenery

Forty original Blender modules (five variations each of playground, picnic
area, court, outdoor fitness station, bicycle parking, trailhead, pocket park
and dog run) share the
vegetation atlas in slots 120–159. All existing plants and street furniture are
unchanged. Geometry includes separate bicycle frames, tires, spokes and fittings.
A module is a camera-facing one-tile scenic sprite, drawn in both renderers
only on stable vacant, unzoned grass beside a local or collector road. Editing
zoning or building across that space takes precedence over the scenery. The
visuals do not confer recreation benefits, buildable facilities, bike trips or
route access, and require no save migration.

Original meshes and material colors are authored for Civic Foundry; there are
no stock models, logos or external textures. Rebuild the editable kit and its
vector projection with:

```sh
blender -b --factory-startup --python-exit-code 1 --python tools/blender_pocket_recreation.py -- tools/blender_pocket_recreation.json /tmp/CF_Pocket_Recreation.blend
npm run format
npm run assets:check
npm run build
```
