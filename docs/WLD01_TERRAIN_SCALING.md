# WLD-01 / 56588: terrain extrema on large fields

Physical terrain generation and the legacy terrain projection scan elevations for their extrema instead of passing the entire field as function arguments. The projection no longer allocates a separate elevation array. The normalization formulas and deterministic random stream consumption remain unchanged; the save representation is unchanged.

Regression coverage exercises both paths on 360 × 360 cells, including hand-checked normalized elevations. This removes two argument-count failures, but does not establish full large-region performance or implement terrain sculpting.
