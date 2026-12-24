# ECO-06: freight supplier shortlist (PIN 58879)

The economy still owns all firm stock, bookings, orders and shipments. A
dispatch round computes a shortlist only for a commodity with multiple pending
local (non-export) orders. Open sellers with stock at least the smallest order
are collected in existing lexical firm ID order. If the shortlist exceeds a
quarter of firm count, discard it and retain sequential search. One-off
searches also retain the original path. Industrial inputs and regional
gateway permits are not indexed.

The shortlist contains only derived offers. During a dispatch round the sender
stock for that commodity can decrease; the payer's financials and recorded
supplier may change, but the firm status, account sector, kind and global
commodity basis do not. Following each successful dispatch, including exports,
refresh the selected seller's offer from the existing firm owner immediately;
no refresh on a refusal or import. The live stock threshold is strict for
local sellers, exactly as before. No sorting of hash-map iteration, numeric
repricing, path or tie policy changed. Cached frontage lists live only for
the dispatch round while the road graph, premises and firm cells are unchanged;
the destination edge set still visits waiting orders in their prior order.
An empty dispatch round or full dispatch fleet skips route setup entirely.
There is no cache in saves or authoritative state.

## Acceptance and performance

- RED: the new test initially failed to compile because SupplierIndex did
  not exist. Final focused/full city suite: **164 passed, 0 failed, 2 ignored**.
  Ordered offer identity, stock and cost bits compared with direct scan across
  repeated sparse searches and successive stock depletion, dense zero quantity
  and a single order. A real dispatch fixture compares entire Economy and
  serialized state between indexed and sequential paths with identical-price
  co-frontage candidates, two depleted shipments in lexical ID order, and an
  additional waiting order with no stock.
- Exact 5,000-firm, 500-order synthetic offer-selection workload; seven warm
  samples of each algorithm, median elapsed time including index build;
  every order checked against the direct scan. Rust 1.98.0 in cloud; release
  profile with LTO disabled and 16 codegen units, same binary for both paths.
  Direct scan 35,502 µs; shortlist 1,379 µs (~25.7×). Run:
  `CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 cargo test --release -p prism-city --lib freight_supplier_index_benchmark -- --ignored --nocapture`
  from engine/prism. This measures supplier lookup only, not end-to-end city
  simulation speed or FPS. Earlier ID-only shortlist regressed in a separate
  default-LTO test; replaced with the refreshed offer cache, not shipped.
- Workspace formatting and prism-city Clippy (all targets, warnings denied) passed. No dependency, save-format or future-fingerprint changes. Local whole
  workspace/Windows verification has not been run by this worker; integration
  requires hosted Rust CI (including played-city fingerprints), Windows build
  and root verification.
