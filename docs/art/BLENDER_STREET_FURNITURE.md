# Blender street furniture (ART-02 / 56246)

The vegetation atlas now includes 30 original street assets: ten each of planted cast-stone containers, municipal recycling bins and reflective bollards. Profile, height, panel/rib geometry, and material vary within each family. No external art or branding is used.

Build the editable Blender 4.3 source and matching geometry export from the same script:

```sh
blender -b --factory-startup --python tools/blender_street_furniture.py -- /tmp/cf-furniture.json /tmp/CF_Street_Furniture_30.blend
```

Compare JSON semantically to `tools/blender_street_furniture.json` (the repository formatter changes whitespace). Each source collection is separate, with material assignments and editable meshes. The atlas compiler integrates visible mesh polygons through its usual clipped SVG-to-PNG pipeline. Slots 0–89 retain the existing flora and crop coordinates. Slots 90–119 are appended. Furniture is small scenery and uses an intentionally legible sprite scale; it does not represent a physical simulation object.

The existing objects pass places furniture on an extra deterministic subset of empty, buildable grass cells adjacent to roads, leaving grass occupied by roads, buildings, service and utility facilities, and depots untouched. It preserves the existing grass and forest planting selections. Furniture never affects paths, budgets, zoning, or saves. Near-symmetric sources use one stable isometric sprite per style in all four camera rotations.
