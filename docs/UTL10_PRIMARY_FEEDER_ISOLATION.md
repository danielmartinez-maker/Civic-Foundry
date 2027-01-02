# UTL-10-PRIMARY: independent primary power feeder switch (PIN 81392)

Inspect an installed power station and select **Isolate primary feeder**.
The switch removes the first actual road group beside that station from its
eligible output frontages. The first remaining physical alternate, if enabled,
becomes its effective home in the existing allocator. Other eligible groups
can receive spare power as before. Roads, the neighborhood's other generators,
water systems, battery stock and health are not physically disconnected or
rewritten. Other generators can still supply the interrupted primary group.

The original alternate-export switch remains independent. If both switches
are isolated, or if no enabled alternate frontage exists, this station
supplies no power, cannot charge or discharge a battery, and reports
**Primary feeder isolated; no usable alternate feeder** at the next utility
pass. Reconnect the primary to restore the usual first group; reconnect the
alternate separately if needed. Weather, physical faults and actual demand
still determine subsequent delivery.

The physical first group follows the existing deterministic RoadGroups order,
rather than storing a road identity that could disappear. Moving or replacing
roads can change which physical group is first. Removing the station also
removes its setting. The control is a typed, journaled City edit with no fee.
The existing Utilities owner holds one independent boolean; the optional
format-2 `isolatedPrimaryPowerPlantIds` list saves stable existing power-station
IDs, omitted when empty. Duplicate and unknown IDs, non-power IDs, null and
wrong types are refused; no new save version.

The native tests use two physically distinct road groups with real power
loads and verify the conservation, independent switches and exact
reconnection. Save round-trip and deterministic continuation are verified in
the same engine. The portable smoke installs actual roads, a station and two
fire services, measures their real power service after each utility pass,
checks undo, redo and reload, and restores both feeders at two viewports.

Remaining scope includes individually selectable physical lines, utility-main
segment isolation and network-level plans.
