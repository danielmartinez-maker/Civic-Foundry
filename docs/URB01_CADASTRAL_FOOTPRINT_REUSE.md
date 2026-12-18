# Avoiding unnecessary cadastral polygon generation

When the road or zone editor triggers a cadastral rebuild, the generator can reuse its most recent immutable geometry. A hit requires exact equality of every eligible zone cell's coordinates, use and four cardinal road-presence bits. Road classification changes and edits beyond all those neighbors can reuse the geometry. A changed zone, newly unbuildable cell or changed road frontage forces a rebuild. The cache stores one result per generator; it is not serialized or authoritative.

The existing caller still replaces the authoritative graph and reconciles lots, canonical buildings and their linked state. Geometry results are unchanged. Tests compare the cached route with forced fresh generation through live edits, save equality, hydration and checkpoint rollback.

To measure just the generator, run:

```sh
node --experimental-strip-types scripts/benchmark-cadastral-footprint.mjs <supported-save.json[.gz]>
```

The 5,000-resident test save has 180 zoned cells and 180 parcels. Across 12 measured alternations of a distant road edit, the median was 0.223 ms with reuse and 8.564 ms regenerating, with exact geometry parity in each sample. This is a measurement of polygon generation only, not an estimate of frame rates or the whole road-edit command.
