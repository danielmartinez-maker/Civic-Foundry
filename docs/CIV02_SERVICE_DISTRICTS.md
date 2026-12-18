# CIV-02: Service district planning

Choose **Inspect**, select a map tile, and open **Service district comparison**. It opens on that tile's district; the selector compares it with any other district. Choose **Refresh district report** to capture current service conditions without advancing the clock. The heading records the report tick; measured access comes from the most recent service pass.

For each department the report shows:

- Measured service access, weighted by the positive modeled demand of occupied buildings with a measurement. An unmeasured department has no rating; a measured zero is real zero service. Occupied buildings missing the last assessment are counted separately.
- Facilities physically in the district, their actual staff and effective local capacity. Capacity is in the department's own units and is not a coverage percentage or a promise of spare capacity.
- Current waiting calls, local assignments, assignments arriving from other districts, and commitments sent out. These are dispatch records, not estimates of trip destinations or total historical responses. One cross-district assignment counts once in each direction, never as a local call.

Districts come from `WorldFoundation`. Each occupied building and facility is classified at its cell center. A shared boundary uses the lowest stable district ID. Legacy maps provide one citywide district; generated maps use their existing administrative boundaries.

The screen allocates no staff or vehicles, adds no district policy or save data, and does no additional work during simulation ticks. Facility capital renewal is unchanged. Player-editable boundaries, timed procurement, and active mutual-aid dispatch policy are not part of this report.
