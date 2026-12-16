# Parcel road-frontage diagnostics

The parcel inspector compares the selected parcel’s recorded cadastral frontage edge references with the current road-cell inventory. It reports how many references resolve to present or missing road cells, and distinguishes missing or unrecognized references from a parcel without recorded frontage. It uses cadastral edge IDs and their road references as its source, and current road cells as the comparison, at the time the inspector is rendered. The measure counts frontage edges, not roads, vehicles, people, trips or reachable destinations.

A missing road prompts inspection or restoration. No recorded frontage prompts inspection of parcel boundaries and access easements. These are diagnostic prompts, not findings of legal inaccessibility. A road cell adjacent to a parcel does not prove network connectivity, legal access, step-free access, or reachable jobs and services. The panel cannot evaluate those properties. References that do not use the legacy integer cell-coordinate format are reported as unrecognized, not missing roads.

The analysis is read-only and adds no save data, simulation state or persistent alert history. This slice does not implement general city alerts or network accessibility analysis; those remain follow-up work.
