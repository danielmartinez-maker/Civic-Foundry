# Maximum prices at individual toll points (TRN-05-TDM, 98511)

Place a toll point using the existing road tool, then inspect that cell. In
**Toll point maximum**, enter 0–4000 whole cents and select **Apply maximum**.
For example, 100 is $1; 0 makes the point free. **Remove maximum** restores the
ordinary citywide price. Setting or removing a maximum is free at an existing
point; constructing the point still costs $1,500.

The maximum applies after the ordinary citywide fixed or traffic-adjusted
price. With a $5 base and traffic-based pricing, ordinary rates are $2.50,
$5 and $10. A $3 cap yields $2.50, $3 and $3 for the respective traffic
conditions, and other points are unchanged. Route choice uses the same
current directional prices as actual charging. Trucks, public transport
and service vehicles remain exempt. Actual amounts collected settle into
the existing Road toll revenue posting; previously collected money is
not reversed or deducted again.

The existing `Tolls` owner keeps one optional integer-cent cap per existing
road point, not a separate ledger or routing model. Removing the point or
demolishing its road clears the cap, so a replacement point does not inherit
it. Older saves are uncapped; format 2 adds only optional
`transportation3R.tolls.pointCaps`, omitted when empty. Duplicate, malformed,
out-of-range and orphaned cap entries are refused at load; explicit 0 is
not the same as the missing field. Typed edits use ordinary Action history
and the recording journal. See [save format](SAVE_FORMAT.md#road-tolls).

This slice does not introduce time-of-day scheduling or gradual price
changes. Those parts of TRN-05-TDM remain open.
