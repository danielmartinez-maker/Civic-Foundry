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
