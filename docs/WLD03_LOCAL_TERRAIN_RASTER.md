# Start a city from a terrain raster

Open **City → Start from a local terrain raster**. Download the example or supply a local JSON file. Selection validates a draft. Nothing changes until you click **Start imported city**, which opens a paused, road-free city. Your previous saved city remains available through **Load** until you explicitly save over it. To begin building, build an access road at a suitable map edge.

The JSON object has exactly these fields:

- `format`: `"civic-foundry-terrain-v1"`.
- `width`, `height`: whole cell counts, each 8 through 128.
- `metersPerCell`: physical cell spacing, 5 through 250 meters.
- `seed`: unsigned 32-bit integer for simulated layers.
- `elevationMeters`: flat row-major array of exactly width × height finite elevations in meters, −500 through 9,000.
- `waterClass`: array of the same length, with `"none"`, `"lake"`, `"river"`, or `"coast"` at each cell.

Rows run north to south, columns west to east. The local coordinate origin is the upper left; v1 uses the same grid with no resampling. There is no geographic coordinate reference system. Water is explicit rather than inferred from a height threshold. The input needs a land boundary and the generated terrain needs at least one buildable boundary cell. Limit is 1 MiB.

Soils, vegetation, groundwater, administrative districts and drainage are simulated. The existing world snapshot saves the resulting world; raw files and drafts are not saved or sent anywhere. The save format is unchanged. Coastal erosion, CRS reprojection, and direct GIS file import are separate work.

## Fit the raster to another local grid

For an optional resample, use format `"civic-foundry-terrain-v2"` and add integer `targetWidth` and `targetHeight`, each 8 through 128. The target must keep the source aspect ratio and physical extent. For example, an 8 × 8 source at 30 m per cell may become 16 × 16 at 15 m per cell. The destination spacing must still be 5 through 250 m. All other fields describe the source; unknown fields, including CRS metadata, are rejected.

Elevation uses bilinear interpolation between source cell centers, clamped at the source edges. Water uses the nearest source cell's explicit class; ties go east or south. A small water feature can disappear on a coarser grid. This is local sampling, not a guarantee of water-area conservation or equivalent drainage. At least one destination boundary cell must remain land; normal world generation still requires a buildable edge. The draft displays the destination grid before the player chooses to start.
