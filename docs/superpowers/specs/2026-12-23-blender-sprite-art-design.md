# Rendered map art

The owner asked for a map with better pictures, animations and speed, in the
style of a bright, toy-like model town. All new code is in Rust. ART-01,
PIN 38931.

## Decisions

- **Pictures from Blender, shown by the current 2D map.** A 3D engine would have
  cost the pixel-exact picking and overlays, and a repaint by hand would not give
  true angles. The owner chose Blender sprites.
- **Models in Rust, Blender renders them.** `engine/prism/art` holds the models,
  colors, street paint and packing. `blender.py` is the only Python, because
  Blender has no interface for Rust.
- **The pictures are in the repository.** Builds need neither Blender nor its
  Python package. This is the one exception to the rule against images, and the
  policy test limits it to `assets/rendered/`. Each file stays below 5 MB.
- **Small edits to the TypeScript map.** Rust computes the map but nothing draws
  it yet. The edits go away when it does.
- **One look per light.** Sun and sky add up to white on level ground, so painted
  streets meet rendered gardens without a seam.

Simulation, saves, controls and the size of the map do not change.

## How a building is shown

A building has four pictures, one for each side it can be seen from. Its front
faces the street beside it. Its garden and its shadow are pictures of their own,
under all buildings, so that neither covers a neighbor.

## Order of the work

1. A sample neighborhood: low-density homes and shops, local and collector
   streets, grass, forest, plants, places to play, and cars. Then faster drawing.
2. All other buildings.
3. Other roads, water, rock, and the remaining vehicles.
4. Light over the day, and motion that respects a reduced-motion setting.

The owner judges the style after the first neighborhood, before step 2.
