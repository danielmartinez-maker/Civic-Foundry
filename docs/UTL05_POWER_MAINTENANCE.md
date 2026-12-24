# Planned power station maintenance

Unplanned failures, repairs and overhauls are in [Breakdowns](UTL05_BREAKDOWNS.md).

Once a city reaches tick 2,400, each standard generating station becomes eligible for a ten-tick maintenance window every 2,400 ticks. The existing stable facility ID assigns its slot on the ten-tick utility cadence. At most one station is offline in a pass. A station can stop only if another station on the same primary feeder also fronts every one of its alternate feeders; otherwise the opportunity is deferred until its next slot. No sole feeder coverage is switched off. Remaining capacity may still be below combined demand, so an additional station improves redundancy. There is no new crew queue, maintenance fee, player policy, or saved state.

The power plant Inspector reports its last utility-pass status, effective versus rated capacity and the next planned opportunity. The existing power allocator removes a station under maintenance from primary generation and alternate exports, preserves normal priority and restores it after the window. Water treatment, potable water and frozen compatibility behavior are unchanged. The current save derives the schedule from its existing clock and unchanged plant IDs, with no migration.
