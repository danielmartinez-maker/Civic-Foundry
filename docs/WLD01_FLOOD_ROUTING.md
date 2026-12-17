# WLD-01 / 85488: design-storm routing scaling

Design-storm routing processes ready cells in ascending index order using a numeric min-heap. This preserves the previous routing order, water accounting, deterministic flood results and save representation while avoiding repeated array shifts and sorted insertions. Other large-world generation and storm costs remain.

Tests cover exact storm accounting, deterministic repeatability and conservation. An opt-in `CIVIC_FLOOD_BUDGET_MS` diagnostic exercises a 400 × 400 all-water field: this machine measured 12,091 ms for flood routing before the change and 621 ms for the entire test after it. These individual runs depend on hardware and load and are not a general performance guarantee.
