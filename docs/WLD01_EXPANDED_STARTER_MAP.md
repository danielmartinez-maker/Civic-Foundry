# WLD-01 / 59805: Coastal starter region and real outside access

New desktop/browser sessions start in a 120 × 72 map: 8,640 build cells, nine times the old 40 × 24 area. Cell scale remains 30 m, so the playable rectangle is 3.6 × 2.16 km. This uses the existing seeded coastal-lowland terrain generator.

A prebuilt regional arterial runs through the map from its north edge to its south edge. A collector and a small local grid meet the arterial near the starting camera. The edge endpoints are ordinary, operational outside freight gateways created by the existing trade and route systems. The starter roads are placed via normal road commands. An initial grant pays their actual construction cost, leaving the original starting treasury available for the player.

Use **Connections** to cycle through outside road entrances and inspect them. Press **Home** with the map focused to recenter on your current city. The road art exposes the outward street bit at the boundary; this does not change routing nodes or create new road classes.

Existing saves retain their dimensions, terrain and roads. The starter roads and grant are not added to loaded saves. The simulation clock starts where it did before and no save schema or road capability changed. This is a larger single city, not a multi-city region or a new highway simulation mode.

Large browser saves use lossless gzip in a separate browser storage key. The decoded envelope is byte-identical to the existing JSON save format. The loader continues to accept the existing V7 and V6 browser storage keys, and a failed storage write is reported as session-only.
