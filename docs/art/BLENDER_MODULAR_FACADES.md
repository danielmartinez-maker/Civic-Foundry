# ART-03: modular street fronts

> Rendered sheets have replaced this art in the game (see "Rendered sheets" in
> [the asset bible](ASSET_BIBLE.md)). The sources stay as a record.

The building atlas now includes two mid-rise residential walkups, two corner shops, and two small industrial workshops from the original _The Street Fronts_ Blender library. This is a texture replacement, not six newly simulated building types. Existing seeded identities select the same slots, including after reload and rotation. The renderer still submits a single sprite per visible building. The other 14 models in the authoring kit have no runtime slot.

| Atlas family        | Style 2 (third style) | Style 6 (seventh style) |
| ------------------- | --------------------- | ----------------------- |
| res_mid_walkup_01   | 58: ochre_steps       | 166: elm_court          |
| com_low_corner_01   | 63: corner_bakery     | 171: green_grocer       |
| ind_low_workshop_01 | 72: machine_shop      | 180: cooperage          |

## Reproduce

Use Blender 4.3.2 and Pillow to recreate the editable sources. Run this in a scratch directory: the scripts create meshes, exports, proof images and a Blender file. No downloaded art or textures are used. Storefront lettering, canopy profiles, brick courses, windows, rooftop services and original surface maps live in the recipe.

```sh
repo="$(pwd)"
mkdir -p /tmp/facade-kit/src
cp tools/modular_facades/src/*.py /tmp/facade-kit/src/
cd /tmp/facade-kit
python src/make_materials.py
blender -b -t 2 -P src/build_facades.py -- "$PWD"
blender -b Facades.blend -t 2 -P src/verify_source.py -- "$PWD"
python src/finish.py
python "$repo/tools/bake_modular_facades.py" "$PWD"
node "$repo/node_modules/prettier/bin/prettier.cjs" --write "$repo/tools/blender_facade_paths.json"
```

The committed projection is the canonical game input: normal builds do not require Blender. It stores the source PNG SHA-256 and checked bounds per facade. The 256×384 original supersamples are rescaled in premultiplied alpha around street grade into transparent 128×192 frames with a target footprint of 112 px. This preserves their 2:1 orthographic view and their published (64,160) registration while matching neighboring lots. The close-view GLBs and source PNGs keep their original scale. The baker samples a 32-color palette with eight nonzero coverage levels. Every resulting span is validated before entering the SVG; nothing is loaded from the source kit at runtime.

## Verification

The asset policy test still checks the six slots. The browser smoke that placed these
buildings was replaced by `tests/smoke/art01_large_buildings_smoke.py`.

```sh
node --experimental-strip-types --test tests/asset_policy.test.ts
```

On base `a9969f6`, independently rendered atlas comparisons found only slots 58, 63, 72, 166, 171 and 180 changed. The 264 other occupied building cells, 18 padding cells and all seven unrelated PNGs were byte-identical. Against the unmodified buildings atlas, game-canvas screenshots differed by 12,861 pixels at 1600×1000 and 13,142 at 1024×650. The new footprints span 111–113 pixels; the earlier atlas included pavement extending to 120 pixels. These runs used software WebGL and do not measure hardware FPS.
