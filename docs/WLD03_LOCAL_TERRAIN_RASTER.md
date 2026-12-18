# Start a city from a terrain raster

Open **City → Start from a local terrain raster**. Download the example or supply a local JSON file. Selection validates a draft. Nothing changes until you click **Start imported city**, which opens a paused, road-free city. Your previous saved city remains available through **Load** until you explicitly save over it. To begin building, build an access road at a suitable map edge.

The JSON object has exactly these fields:

- `format`: `"civic-foundry-terrain-v1"`.
- `width`, `height`: whole cell counts, each 8 through 128.
- `metersPerCell`: physical cell spacing, 5 through 250 meters.
- `seed`: unsigned 32-bit integer for simulated layers.
- `elevationMeters`: flat row-major array of exactly width × height finite elevations in meters, −500 through 9,000.
- `waterClass`: array of the same length, with `"none"`, `"lake"`, `"river"`, or `"coast"` at each cell.

Rows run north to south, columns west to east. The local coordinate origin is the upper left; no geographic coordinate reference system or resampling is applied. Water is explicit rather than inferred from a height threshold. The input needs a land boundary and the generated terrain needs at least one buildable boundary cell. Limit is 1 MiB.

Soils, vegetation, groundwater, administrative districts and drainage are simulated. The existing world snapshot saves the resulting world; raw files and drafts are not saved or sent anywhere. Save V33 is unchanged. Coastal erosion and direct GIS format import are separate work.
