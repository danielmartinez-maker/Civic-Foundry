# PRF-01: Reproducible CPU and rendering benchmarks

This is diagnostic engineering tooling, **not** a new source of simulation authority. It does not modify gameplay state, persisted formats, renderer output or existing performance acceptance thresholds. Benchmark measurements must accompany the exact source revision and runtime environment; neither timings nor hardware GPU support are assumed portable.

## Simulation CPU benchmark

Use Node 22+ from a clean checkout:

```sh
npm ci
node --experimental-strip-types scripts/benchmark-simulation.mjs --fixture baseline --seed 42 --runs 5 --warmup 50 --ticks 500 --output baseline.json
node --experimental-strip-types scripts/benchmark-simulation.mjs --fixture roads --seed 42 --runs 5 --warmup 50 --ticks 500 --output roads.json
```

Each independent sample creates a new `SimulationCore` and a flat, buildable `TerrainGrid` with a fixed seed and sufficient starting funds. `baseline` measures a 24×16 empty city. `roads` measures a 48×32 city with four deterministic rows of local roads (fixed geometry and placement order). Reported `roadsPlaced` is the number of successfully placed road cells.

The runner executes `warmupTicks` first, times only `SimulationCore.step(measuredTicks)`, then records the resulting authoritative Save V27 envelope outside the timed section. Every sample must produce the same canonical serialized-save SHA-256 hash. Divergent hashes cause the command to fail, regardless of the wall-clock samples. That check does not establish cross-platform numerical parity or prove save continuation; those contracts remain in existing tests.

JSON fields include:

- `sourceHead`, scenario name, seed, dimensions, road cell count, warmup ticks and measured ticks;
- Node/CPU/OS architecture, logical processor count and physical memory;
- per-run elapsed milliseconds, heap before/after and delta, final tick, save version and full save hash;
- a median and nearest-rank p95 of elapsed milliseconds, and `samplesAgree` for deterministic equivalence.

The heap values are snapshots before/after the timed work, **not** peak-memory profiling. The measured window excludes setup, teardown and serialization; it includes normal runtime allocations. Never set simulation behavior from a timing result.

To check the runner's contract during development:

```sh
node --experimental-strip-types --test tests/kernel-simulation.test.ts
npm run verify:fast
```

## Browser rendering / GPU diagnostic

First build the current candidate, then run the existing Chromium+Playwright camera replay:

```sh
npm run build:typescript
python -m pip install playwright==1.55.0
python -m playwright install chromium
python tests/perf/camera_replay.py --runs 3 --frames 120 --graphics software --output camera-swiftshader.json
```

On a genuine GPU-enabled host you may instead use `--graphics system --headed`, and **must verify the reported adapter** before describing the result as hardware GPU evidence. Each run creates a fresh browser page and a paused, seeded 112×80 city, then alternates the traffic-volume overlay off/on while replaying the same camera path. The fixture and viewport are held constant.

The browser report has three distinct measurements:

1. Frame callback intervals (median, nearest-rank p95, minimum, maximum and share slower than 50 ms). These measure frame pacing and can be affected by compositor scheduling, throttling and unrelated browser work.
2. CPU time spent by the camera movement call, excluding subsequent frame rendering.
3. Optional `EXT_disjoint_timer_query_webgl2` GPU elapsed queries across camera/render frames. Availability, disjoint state, queries issued and returned samples are explicit. Disjoint or unfinished queries are not counted. Query elapsed time is **not** a measure of entire display-frame latency or guaranteed to cover every rendering operation.

The default software renderer cannot establish real GPU hardware performance. The runner does not invent GPU times when the timer extension is missing. Compare candidate against baseline only with the same browser build, GPU/driver, browser mode, viewport, map/seed, overlay and sample configuration. Use multiple runs; compare distributions, not a single timing. No universal FPS or millisecond threshold is asserted.

## Acceptance and limits

- Seeded CPU repeats must have identical authoritative hashes at the same ending tick; the runner aborts on divergence.
- Malformed fixture IDs, noninteger/negative counts, unsupported options and invalid seeds must fail before any benchmark starts.
- The benchmark includes a fixed unloaded and road-network workload; the browser replay includes a fixed dense scene and two overlay conditions.
- CPU and GPU timings are diagnostic evidence, separate from deterministic work-count budgets already recorded in `tests/kernel-performance-evidence.md`.
- Profiling the full Electron/Windows host, GPU driver-level counters, real-time active simulation+render load, worker-count parity and production hardware-tier thresholds are outside this bounded PRF-01 instrumentation slice. Those require distinct acceptance evidence, not extrapolation from software rendering.

## Initial measured CPU evidence (Windows workstation)

Recorded 2026-12-16 against implementation merge commit `7822c3a1b46f06871bb8169d97b86b39a85e85f0`. Environment: Windows, Node v24.23.0, Intel Core i7-12650H. Each fixture used seed 42, five independent core instances, 50 warmup ticks and 500 measured ticks. Full Save V27 output hashes agreed across all five runs for each fixture.

| Fixture | World | Placed road cells | Measured samples (ms) | Median (ms) | Nearest-rank p95 (ms) | Final tick | Reproducible save SHA-256 |
| --- | --- | ---: | --- | ---: | ---: | ---: | --- |
| baseline | 24×16 | 0 | 152.243, 75.930, 67.870, 81.109, 70.317 | 75.930 | 152.243 | 550 | `19dcdc7616e46c778779b33a6ddca90f2681469e58227df02a2ae9c20bb9c111` |
| roads | 48×32 | 176 | 254.948, 196.310, 212.639, 182.249, 175.926 | 196.310 | 254.948 | 550 | `2d6810d54e0aa80efddd21679ea5c7872d5194974f1eb56b1adfd29764ba2b99` |

These are informational machine-specific timings, **not CI benchmarks, regression ceilings, or direct before/after speedup claims**. The five-sample p95 equals the maximum by definition. Different fixture sizes and road counts mean cross-fixture timing ratios cannot be interpreted as isolated transportation overhead. For regression investigations compare each named fixture to the same fixture on another commit under matched hardware, runtime, thermal and process conditions.
