# WLD-01 / 51645: channel proximity scaling

Flood susceptibility uses the nearest channel endpoint only within two cells. Hydrology marks those bounded neighborhoods once, then looks up each cell's factor. This preserves the Chebyshev distance, weights, rounding, deterministic output, and save representation while replacing a cell-by-channel scan with bounded work per endpoint and cell.

The hydrology test compares every susceptibility against an independent endpoint scan, including a field without channels. An opt-in diagnostic time budget can be run with `CIVIC_HYDROLOGY_BUDGET_MS` and the test name `explicitly configured time budget`; the budget depends on hardware and load and is not enabled in normal CI. Other hydrology and world-generation costs still limit large maps.

On this Windows machine, the 360 × 360 diagnostic measured 2,682 ms before the change and 2,149 ms after it in isolated runs; another after run completed in 1,621 ms including fixture setup. These single runs are noisy and do not establish a general performance guarantee. The original 1,500 ms target was not consistently achieved.
