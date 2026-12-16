# WLD-01 / 56606: watershed aggregation scaling

Watershed generation counts membership in one pass and selects the highest-accumulation channel per watershed in another. Channel ties retain the existing locale comparison of IDs, and outlet ordering, IDs, snapshots, authority and save formats are unchanged. This avoids scanning all cells and channels once per watershed; other graph construction and world-generation costs remain.

A test compares membership and primary channels with independently recomputed summaries. An opt-in `CIVIC_WATERSHED_BUDGET_MS` diagnostic runs a 160 × 160 all-outlet field; this machine measured 2,849 ms for the complete test before the change and 152 ms afterward, including drainage graph setup. These single runs are hardware- and load-dependent, not a general performance guarantee.
