# PRF-02 — Memory, Save, and Spatial Index Budgets

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

**Work package:** PRF-02 / claim 81873. This adds read-only diagnostics for the currently authoritative TypeScript simulation. It does not modify saves, spatial index internals, simulation scheduling, or gameplay state. The existing `GeometryIndex` is derived from `WorldFoundation`; the index is not an independent authority.

## Run a reproducible sample

Node.js 22+ is required; use a clean repository checkout with dependencies installed. Run the following from the repository root:

```sh
node --expose-gc --experimental-strip-types --test tests/perf-budget.test.mjs
node --expose-gc --experimental-strip-types scripts/perf/memory-save-budgets.mjs \
  --seed 9123 --width 32 --height 24 --ticks 4 --queries 128 \
  --max-save-mib 16 --max-gzip-mib 4 \
  --max-index-ms 2500 --max-heap-growth-mib 64
```

The CLI writes a single JSON object to stdout. Redirect it to an **untracked** report outside the source tree, or under the ignored `test-artifacts/` directory, if evidence needs to be retained. It returns exit code **0** when every configured budget and invariant passes, **1** on any violation, and **2** for invalid arguments or workload execution errors. The `--expose-gc` flag is mandatory when specifying a heap-growth budget; without it the heap budget deliberately fails closed instead of claiming success. Without a heap limit, memory is measured but not enforced.

## Workload and measurement contract

The diagnostic builds an isolated `SimulationCore` using the `rolling_uplands` generated-world preset, advances the specified number of deterministic ticks, then serializes the accepted Save V27 envelope using `serializeCore`. It records exact UTF-8 JSON bytes, level-6 gzip bytes, and the SHA-256 hash of the JSON payload. Compression is informational: gzip is not automatically the format used by the desktop save UI.

It queries the actual `WorldFoundation.spatialIndex` for block, neighborhood, and district polygons at a fixed sequence of interior sample points. The index-query phase alone is timed. Every indexed result is then checked against the authoritative geography hierarchy's direct point query, outside the timed phase. The query digest includes coordinates, kind, ordered entity IDs, and therefore changes if spatial results change. The diagnostic serializes the core again afterward and verifies that the two authoritative save hashes match; it must not advance RNG or mutate game state through diagnostic reads.

With exposed GC, heap usage is sampled after collection before creating the isolated fixture and again after the workload. The nonnegative difference represents **retained heap of the fixture and measurements**, not evidence of a memory leak or an upper bound on peak usage. Resident-set size and hardware/Node metadata are included as context. The spatial query milliseconds and heap readings depend on runtime and host conditions; only hashes, sizes, lookup parity, and mutation invariants are expected to repeat exactly for the same revision, seed, and inputs.

## Defaults, limits, and interpretation

| Parameter | Default | Accepted values |
| --- | ---: | --- |
| `--seed` | 81873 | 0 through 4294967295 |
| `--width`, `--height` | 32 × 24 | Each 8 through 256; area at most 16,384 cells |
| `--ticks` | 20 | 0 through 10,000 |
| `--queries` | 512 | 1 through 20,000; each point queries three geography levels |
| `--max-save-mib` | 16 | 1 through 4096 MiB of raw JSON |
| `--max-gzip-mib` | 4 | 1 through 4096 MiB of gzip data |
| `--max-index-ms` | 2500 | 1 through 600,000 milliseconds |
| `--max-heap-growth-mib` | Unset | 1 through 4096 MiB, requires exposed GC |

These are **guardrail defaults for the small built-in fixture**, not guaranteed production hardware targets or memory budgets for arbitrarily large regions. Specify larger world dimensions to investigate scaling and establish hardware-specific thresholds based on repeated stable runs. Invalid configurations are rejected before constructing the world.

In addition to the numeric limits, a mismatched spatial result or changed authoritative save digest always fails, even when timing and memory thresholds are generous. Tests cover deterministic hashes, lookup parity, read-only behavior, malformed arguments, and budget failure conditions. Run both the focused test and `npm run verify:fast` before publishing evidence. The focused `.mjs` suite is intentionally invoked explicitly because the repository's `npm test` script currently discovers `tests/*.test.ts` only.

## Boundaries and follow-on opportunities

The current indexed measurement covers *geography polygons*, not every spatial domain. `GeometryIndex` currently retains separate linear scans for nearby points and channel proximity; this package does not optimize those implementation paths or allocate save versions. Future spatial-index work should benchmark candidate density, memory against map area, and those unindexed proximity paths before making owner-level changes. For full simulation tick and GPU camera performance, use PRF-01's separate seeded fixtures. This tool is a repeatable regression measurement and guardrail, not proof of native Prism authority transfer, GPU performance, or a long-horizon leak-free process.
