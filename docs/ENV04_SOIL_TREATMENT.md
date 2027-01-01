# ENV-04: municipal sewage-soil treatment

Use Inspect on a dirty, vacant, unzoned tile with no surveyed parcel or standing
building footprint. The existing modeled sewage-dirt index is shown on a
0–100% scale. One job removes the smaller of the actual dirt and 25 percentage
points, for a flat mobilization and treatment fee of $100. A clean tile has no
job; a small final job costs the same fee. The quote shows the remaining index
and rechecks the dirt when the player commits. No treatment occurs on water,
active flooding, roads, occupied or zoned land or overlapping legal parcels.

The City verifies the site and funds before changing anything. Soil remains the
only authority for dirt, Treasury the only cash authority. The job is a journaled
edit; the dirt reduction is the only new sink. It does not move pollution to a
neighbor, add a different contamination stock, invent mass units or change
terrain elevation, water flow or vegetation. Monthly runoff and natural decay
remain the existing model; recurring spills can contaminate the site again.
Health harm and potential water yield use the existing Soil functions.

The save format remains 2. The existing optional `soil` cells and treasury
postings store all effects; a zero dirt entry is removed. Undo, redo and replay
use the ordinary action journal. This is a deliberate single-site immediate
treatment model, not a long-running contractor assignment, private remediation,
groundwater chemistry or corridor protection.

## Verification

From `engine/prism`: `cargo test -p prism-city --lib municipal_soil_treatment`.
The portable housing smoke invokes `tests/smoke/rust_soil_treatment_smoke.py`
at both standard viewport sizes. It uses a reproducible pre-existing Soil
spill and the actual game, not a separate simulation.
