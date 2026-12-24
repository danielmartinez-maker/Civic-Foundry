# PRF-05: explicit browser-save recovery

The browser retains named slots for current compressed data, current plain data,
and a historical plain copy. A failed ordinary Load continues to refuse corrupt
or newer-format data without changing the city or the persistent slots. It does
not try an older copy automatically.

If a lower-priority stored slot exists when Load fails, its error offers
**Menu → Recover another stored copy**. This action tries only lower-priority
slots in order, at most three, and uses the existing atomic city decoder. The
first readable copy opens with its actual tick displayed. Slot order does not
prove chronological age, so the control does not describe another copy as
necessarily earlier in the same city. The player must press Save to replace
browser storage; the original failed and recovered slot strings are never
rewritten during recovery. If no other copy decodes, the current city and all
raw slots remain unchanged.

The action is session-only and hidden outside a failed-load recovery workflow.
Saving, another normal Load, starting a different city, or successfully
recovering dismisses the pending recovery; the existing request counters
also discard stale asynchronous operations. The normal successful loading path
does not scan or parse alternatives. The recovery path allocates and decodes
one candidate at a time. This is not a persistent backup history, a repair
mechanism for a single damaged slot, or a new save format.

Focused regression: `python tests/smoke/rust_recovery_smoke.py` on a production
build, including corrupt packed data, invalid JSON, newer-format refusal,
alternative failure, and preservation of raw stored bytes. The test reports
browser elapsed time for a controlled explicit recovery; it is not a general
performance or FPS benchmark.

Local evidence: prefeature Chromium failed the recovery instruction assertion. The
production build, scoped Rust Clippy and format checks, 69/69 verify:fast tests,
and both 1600×1000 and 1024×650 recovery smoke runs passed. Elapsed explicit
recovery was 399.4 ms and 266.9 ms respectively on a real 24×24 plain city.
The small fixture keeps multiple full raw saves within localStorage quota.
A delayed decompression fixture also proves that a subsequent Load cancels
a pending recovery before it can replace the running city.
