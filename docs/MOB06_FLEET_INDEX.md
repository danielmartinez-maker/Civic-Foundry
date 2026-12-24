# MOB-06: Indexed fleet preparation (34078)

The fleet is still authoritative in `transit/fleet.rs`. Previously its preparation pass scanned every unit for every transit line and repeated a full-fleet count for each candidate depot or contractor check. This is particularly expensive with many lines and depots.

The pass now builds transient lookup-only indexes of ordered unit IDs by line and depot/contract occupancy. The unit IDs enter each bucket in the original numeric BTreeMap order, and lines and candidate depots retain their existing iteration order. Index updates accompany unit trimming, retirement, acquisition and contractor reassignment. Earlier lines may retire units assigned to disabled later lines; those IDs are filtered when the later line's bucket is taken. The indexes are discarded after preparation. No persistent fields, save version, maintenance timing, fare or dispatch semantics change. The existing retirement candidate scan remains.

## Verification

`cargo test --release -p prism-city --lib fleet_index_` ran two passing tests. One compares complete Fleet and Line states with the previous scan-based implementation over 150 varying scheduling passes (0, 1, 5, 23 and 101 lines with ample and constrained depots), varying enabled lines and targets, including maintenance, in-service and idle units. The other explicitly exercises numeric retirement order and contractor reassignment. All exact comparisons passed. The complete prism-city release library suite passed: 154 passed, zero failed, one intentionally ignored benchmark. Rust formatting passed on the claim-based composition. After refreshing to ed55b08, the complete release prism-city suite passed 164 tests, zero failed, two ignored manual benchmarks; release Clippy (library and tests, -D warnings) and formatting passed. The subsequent 38ddc52 update was roadmap-only, and the exact runtime blobs were unchanged.

Manual same-binary benchmark:
```
cargo test --release -p prism-city --lib fleet_index_benchmark -- --ignored --nocapture
```

Mean per-pass wall-clock time over eight runs, clone/setup excluded, same synthetic steady-state allocated fleet; old/new outputs matched in every timed run:

| Lines | Units | Previous scan | Indexed | Ratio |
| ---: | ---: | ---: | ---: | ---: |
| 20 | 120 | 0.011 ms | 0.024 ms | 0.48x |
| 200 | 1,200 | 0.829 ms | 0.451 ms | 1.84x |
| 1,000 | 6,000 | 29.885 ms | 7.303 ms | 4.09x |

The small workload incurs 0.013 ms additional index setup. A separate small-fleet allocator would duplicate the decision path for negligible absolute cost; this change intentionally has only one production allocator. The benchmark is a scheduling microbenchmark, not a whole-city tick or FPS measurement. It does not time networking, rendering or inactive-line retirement. Runtime depends on hardware and workload. Synchronized timetables and crew optimization remain open.
