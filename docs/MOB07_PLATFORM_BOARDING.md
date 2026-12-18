# Shared platform boarding (MOB-07)

Fleet-backed vehicles boarding at the same stop share a per-tick throughput limit. Surface stops allow 140 passenger-weight units per tick; metro stations allow 600. These game values preserve each platform's largest supported single vehicle's existing boarding throughput. Stop IDs keep budgets separate; simultaneous vehicles consume each budget in the existing deterministic vehicle-ID order. FIFO applies within each stop/line/direction queue; this does not guarantee fairness across lines. The inspector now distinguishes waiting passengers, vehicle occupancy, and shared boarding throughput.

The gate limits boarding only. Alighting and forming transfers still happen first; FIFO, vehicle seating, scheduled dwell, last-tick boarding, and fare/refund rules are unchanged. Passengers not admitted remain in the existing queue unpaid, without extending vehicle dwell. The gate resets each tick, so no persisted fields or migration are needed. This is not a platform holding cap, priority dispatch rule, or new maintenance system. The legacy no-fleet path is unchanged.

In a three-bus fixture, first-tick boardings were 60, 60 and 20 rather than 180 overall. The last queue retained weights 5 then 35 in FIFO order; its remaining 40 boarded next tick, and its fare total advanced from $80 to $240. Loading between ticks produced the same continuation.
