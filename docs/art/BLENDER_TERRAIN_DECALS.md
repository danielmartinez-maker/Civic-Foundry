# ART-03 terrain decal kit

Eighteen editable Blender collections add surface variation to the ground:
meadow gravel and exposed loam, forest leaf litter and forked roots, and
fractured scree. Each family has six pieces. Landscapes retain the existing
lighting and grid readability; this art has no effect on building access,
terrain costs, routes, or saves.

The existing terrain variant picker already selects the styles. The asset
baker adds these faces to both existing slots of each land biome in styles
2, 5, and 8 (zero-based). Water and the other sixty-two slots are unchanged.
The overlay is baked into the base tile inside the original 128 × 64 diamond,
inset from the seam. It adds no texture, runtime layer, sprite, or draw call.
The existing terrain atlas remains 1024 × 640 (2.5 MiB as uncompressed RGBA8).

The geometry and materials were authored specifically for Civic Foundry using
Blender meshes; there are no third-party textures, models, or fonts. The
editable source is the Blender generator `tools/blender_terrain_decals.py`.
It can also export an optional editable `.blend` collection set. The
production baker reads only the validated text projection, so CI and players
do not need Blender.

## Rebuild and verify

Run from the repository root with Blender 4.x and the normal Node/Python build
tools:

```sh
blender -b --factory-startup --python-exit-code 1 --python tools/blender_terrain_decals.py -- --projection tools/blender_terrain_decals.json
npm run format
npm run assets:check
npm run build:typescript
python tests/smoke/art03_terrain_decals_smoke.py
```

Use `--blend-file <scratch-path>.blend` after the projection argument when
editing the kit. Keep the binary off the repository. The focused asset policy
tests verify the slot footprint, exact preservation of the unmodified groups,
distinct silhouettes, per-slot face budget, and rejection of malformed input.
The isolated Chromium/WebGL smoke checks that the existing renderer picks
all eighteen slots at runtime, keeps their identities across camera turns,
and leaves Save V29 serialization unchanged.
