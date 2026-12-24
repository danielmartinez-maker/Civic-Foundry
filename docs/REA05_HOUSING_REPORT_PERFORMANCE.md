# Housing report performance (REA-05, PIN 76436)

Rust housing vacancy and affordability readouts now collect band and tenure totals from one pass over ordered cohorts. An ordered merge with market buildings eliminates repeated offer searches. Each building uses one bounded B-tree range visit instead of six individual cohort lookups and price searches. No new authority, cache, saved fields, changes to market prices, residents' choices or vacant capacity.

Home derives Ord over address, band, tenure in that field order. Address uses its fixed-size coordinate text ordered lexicographically; for a city grid, each cell has one deterministic coordinate name. Band order Lower/Middle/Upper and tenure order Renter/Owner match BANDS and TENURES. Market::new sorts unique building addresses and emits both tenure offers (even when capacity is zero); Market::buildings returns their exact rental/owned pairs with the corresponding purchase. All floating-point sums still visit the same cohort subsequence as before. Totals are not reconstructed from sums of independently accumulated bands. Homes temporarily absent from the market still count toward resident totals, but contribute no rent burden; the market's own buildings alone receive building rows.

## Verification

Release reference fixture: 4,096 addresses, mixed occupied/vacant and missing offers, all bands and tenures, fractional weights and unplaced residents. Old and new serialized report fingerprint: `23aa6e9d0d99678c`. The local save representation is unchanged by the report queries. Exactly 154 city library tests passed after optimization, none failed. Separate direct tests assert exact cohort and building fields for a mixed occupied/vacant/missing-offer market and a market with no offers.

Benchmark command from engine/prism: `cargo test -p prism-city --lib --release housing_report_reference -- --nocapture`. Release profile, same cloud host, one synthetic workload, 30 repeated paired calls to vacancy and affordability reports, excludes market construction and serialization. Baseline 540.729 ms, optimized 59.133 ms (~9.14x for this workload). This is not whole-city tick or FPS evidence, and shared-host timing can vary.

Claim #737 accepted at `8ccfdbe9bacfea54b5b555a6b01cc6085d31bb86`. Wider affordability policies and covenants remain available.
