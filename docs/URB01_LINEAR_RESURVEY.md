# URB-01: Deterministic cadastral resurvey cost

Claim #729 (PIN 68780). Rust is the authoritative simulation. This slice modifies only
the existing cadastral resurvey implementation in prism-domain; no save fields,
world rules, network rules, parcel permissions, or dependencies change.

## Scope and exactness

The former outline canonicalizer materialized every cyclic rotation of both
orientations. A ring with n retained coordinates created 2n candidate vectors,
each containing n tuples. The replacement compares two surviving candidate
starts, excludes a run of inferior candidates at the first unequal tuple,
and constructs only the least rotation for each orientation. It compares
those two results using the same lexicographic ordering. This bounds rotation
work and copied tuples to linear in n, instead of quadratic. Straight-point
removal, coordinate rounding, unsigned bit ordering, signed-zero normalization,
and orientation selection remain unchanged.

District coverage now indexes each graph's parcel references by district in
one pass. Within each district the references preserve the graph's original
order. The set of district identifiers retains its prior sorted order. The
same polygons enter the same sequential union operations; no union is
elided, batched, reordered, or cached. Errors remain propagated. Protected
parcel tests and lineage rules are unchanged.

## Tests and benchmark

The test-only commit failed to compile because the two new helpers did not
exist. Adding them passed the initial four focused tests. Further regression
tests compare the former exhaustive rotation oracle against all ternary
tuples through length eight, long repeated keys and reversed orientation.
The district test compares the index to original filtered parcel order and
checks unchanged resurvey; retained regression tests also cover protected
and changed parcels.

Reproduce the focused release microbenchmark:

```sh
cd engine/prism
cargo test --release --locked -p prism-domain --lib benchmark_outline_rotation -- --ignored --nocapture
```

Cloud Rust 1.98.0, 4,096 coordinate tuples, nine samples, same input in both
orientations; reference and replacement results are asserted identical.
Median time for **rotation only**: old exhaustive oracle 27,581,193 ns
(27.581 ms), optimized 42,733 ns (42.733 µs), approximately 645x in this
adversarial long-outline microbenchmark. This excludes graph creation,
straight-point simplification, polygon union, rendering and full city ticks.
It is not an FPS or whole-city speed estimate. Timing is not an assertion and
will vary by machine and contention.

The final local domain suite (including signed-coordinate and reversed
orientation regression) passed 69 tests, zero failures, two ignored (manual
benchmark and existing opt-in case). Domain clippy with all targets and
warnings denied passed. Broader workspace, browser and packaged Windows
acceptance are integration gates, not claims of this microbenchmark.

Full local `npm run verify` on the original implementation runtime
(`bbb73283659aa5c5189b211564292cbf8f89272a`) also passed: 69 Node checks;
364 Rust workspace tests, zero failures, two ignored; formatting, workspace
clippy, eight atlas contracts and production WASM build (four atlases).
Hosted CI and Windows checks on that exact head passed. The refreshed PR
includes subsequent main changes and requires its own hosted integration
checks; these earlier counts establish the original implementation only.
