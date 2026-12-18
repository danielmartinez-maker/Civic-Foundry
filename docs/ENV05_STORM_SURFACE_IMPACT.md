# Storm surface impact

Under City → Storm surface impact, enter a coordinate or use the inspected tile.
Compare a proposed sealed percentage against current modeled cover during the
same rainfall event. Tile depth and the citywide infiltration/runoff budget
come from two runs of the existing FloodModel against current terrain and
drainage. The two surfaces differ only at the selected tile.

Roads and occupied compatibility buildings are treated as fully sealed for this
estimate. Other surfaces use the modeled soil with no added sealing. The
comparison accepts land tiles on maps up to 20,000 cells, 0–300 mm rain over
1–24 hours and 0–100% proposed sealing, all in whole numbers. This is an
illustrative planning estimate, not a permit, a drainage redesign or a
real-world forecast. No storm is published and no terrain, event journal,
transit, treasury or save field is changed. Re-run following map edits.

Verify using the ENV-05 fixture in world-foundation-integration.test.ts and the
dedicated production Chromium smoke. The controlled paved-to-permeable
retrofit adds 32.4 m³ infiltration and subtracts the same runoff under identical
rainfall; the save and exact reloaded result are unchanged.
