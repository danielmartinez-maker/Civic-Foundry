
## WLD-01 / 35458: large hydrology fields

Hydrology generation computes elevation and accumulation extrema by scanning the fields. This avoids passing every cell as a function argument, which previously made sufficiently large fields fail with a JavaScript argument-limit error. The scan preserves the existing drainage graph, watershed assignments, channel and susceptibility formulas, and save representation.

The hydrology regression covers 360 x 360 cells and checks that watershed membership and outlet accumulation each account for every cell. This is a hydrology-stage improvement, not a claim that full regional world generation or terrain sculpting is complete. The separate terrain generation and legacy adapter argument limits are addressed in [WLD-01 / 56588](WLD01_TERRAIN_SCALING.md); other large-world costs remain.
