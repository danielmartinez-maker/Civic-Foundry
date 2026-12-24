# District procurement refresh

CIV-02, PIN 94234. This is a derived-only optimization to the existing Rust
district Inspector. No new policy or timed procurement is introduced.

- The browser uses the rendered procurement view and its ordered click targets
  from one evaluation of district reports and capital renewal quotes. It no
  longer resamples both on the same synchronous refresh. The HTML-only game
  API remains available for the played-city checks.
- The city keeps only the twelve visible eligible quotes, with a separate exact
  eligible total. It retains `condition.total_cmp`, the existing locale-order
  facility identifier comparison, and stable original insertion order on equal
  keys (buildings before fleets when the keys match). The underlying service
  quote, coverage, staffing, cross-district assistance and treasury owners are
  unchanged. No quote is accepted or reserved by reading a view.
- The click target still requires the facility at the captured cell to have the
  captured facility ID; the view is never authority for procurement.

For ranking selectivity, run the native focused tests and the ignored
same-process benchmark at the same optimization level:

```sh
cd engine/prism
cargo test -p prism-city --lib bounded_ranking_matches_stable_full_sort
cargo test -p prism-city --lib ranking_benchmark -- --ignored --nocapture
cargo test -p prism-game --lib district_view_binds_the_same_worn_assets_it_displays
```

The benchmark uses 20,000 eligible quotes, clones the same fixture outside the
timed region, and alternates the old stable full-sort ranking and the bounded
ranking. It does not measure total city tick time or frame rate.

## Measured verification

Native optimized + debuginfo test profile, same cloud environment:
the 20,000-candidate ranking benchmark first run measured 9.847 ms median
for the full sort and 1.364 ms for the bounded ranking (7.22×); three repeat
pairs were 18.712/2.682, 14.497/2.545, and 19.406/2.364 ms. The observed range
of relative speedup was 5.7–8.2×; absolute CPU timings varied under concurrent
cloud workloads. This measures ranking only, not whole-city ticks or FPS.
The retained vector never exceeds 12 entries.

Focused ranking and worn-city presentation regressions passed; both new APIs
were initially absent in the test-first compile checks. All native city
library tests passed (174 passed, 3 ignored); all game library tests passed
(60 passed). Formatting and `npm run verify:fast` passed (69 Node tests).
The optional browser smoke `tests/smoke/rust_procurement_smoke.py` exercises
real district selection, citywide refresh and rendered button navigation at
both desktop viewports with a disposable worn living-city save; its execution
requires a fresh WASM build. Production `npm run build` passed on the exact
prospective runtime tree `0e3b1c2333af4575dd1384e988bf4fbd1228bc34`
(composed on main `3723601`, including heat waves, fleet index and replay audit).
The Chromium smoke passed at 1600×1000 and 1024×650: the worn city was loaded,
district and citywide selection changed and refreshed, and clicking the last
and first actual rendered procurement buttons navigated to their own facility
coordinates without changing the save. The subsequent `da794ef` main change
archives an economy claim only; the runtime tree is unchanged. Current
played-city future fingerprints are unchanged by this implementation.

Final integration refresh: main `cc855c5` additionally contains the PRF-05
explicit browser-save recovery and RSK-02 claim registration. The six CIV-02
files are unchanged apart from this verification note and the claim evidence.
The earlier composed browser pass is not a rerun of the recovery interaction;
the final exact hosted checks and an integrated procurement smoke are required.
