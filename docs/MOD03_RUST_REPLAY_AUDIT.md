# Native Rust replay audit

MOD-03, claim 38163. The old TypeScript replay CLI was retired with that engine.
This opt-in developer tool exercises the same Rust City save/load and tick APIs
as the shipped simulation. It is not a second simulator or gameplay control.

From the repository root:

```sh
cd engine/prism
cargo run --locked -p prism-game --example replay_audit -- --ticks 100 --every 10
cargo run --locked -p prism-game --example replay_audit -- --save /path/to/copy.json --ticks 51 --every 20
```

It also plays [recordings](KRN06_RECORDINGS.md) again, with `--recording`.

Keep an original save. The audit reads only the selected regular file (at most
64 MiB) and alters in-memory copies only. Without a file it builds the current
living city fixture. It accepts 1 to 2,000 ticks, intervals of 1 to 2,000 ticks,
and at most 100 checkpoint intervals. The initial checkpoint and final
partial interval are always included. This is bounded diagnostics, not a
full large-city performance benchmark. Runtime grows with the size of the
city and the number of steps and checkpoints.

At offset zero, a continuation starts from the uninterrupted city's serialized
state. Both run the same number of ticks. At each checkpoint the exact Rust
serialized bytes are compared, and the continuation is loaded again from its
own bytes and immediately compared to the uninterrupted reference. A failure
stops further replay. Neither hash collisions nor matching high-level
population numbers can hide serialization disagreement.

The versioned JSON output records the actual initial tick, requested tick
horizon, interval, and each verified checkpoint's offset, absolute tick,
and compact FNV-1a fingerprints of the three serialization samples. Those
fingerprints are explanatory only; exact bytes decide the result. On a
difference, the first JSON Pointer is reported in stable key/array order
without raw city values. A null pointer denotes a byte-format difference
where parsed JSON values agree. The root pointer is the empty string.
The phase is `continuation` or `round_trip`. The output intentionally contains
no clock timings, local paths or machine identity and is reproducible across
repeated runs on the same inputs and game build.

Exit status is 0 for exact agreement, 2 for a divergence (with JSON output),
and 1 for invalid options, input/load, serialization or simulation errors.
No live runtime, save schema, historical oracle or gameplay fingerprints are
changed by this tool. This does not prove all possible cities/commands or
measure FPS; existing played-city tests continue to cover broader acceptance.

Focused checks:

```sh
cargo test --locked -p prism-game --example replay_audit
cargo clippy --locked -p prism-game --example replay_audit -- -D warnings
```

These explicitly exercise the example's own tests rather than relying on
the workspace's default unit-test target selection.

## Verification

At accepted claim commit a4fdd3d7, native Rust 1.98 ran all six focused example
tests and strict Clippy successfully. An independent direct native test-first
run of the two original contract tests failed as expected on their placeholders.
The CLI passed 51 ticks from the living fixture (absolute checkpoints 110, 130,
150, 161). A disposable copy of the existing 5,000-resident V29 fixture passed
15 ticks (absolute checkpoints 250, 255, 260, 265). Every checkpoint agreed
byte-for-byte both before and after reload. The legacy input SHA-256 was
unchanged. No speed, current browser or FPS claim is made here.

On recompose with main 83333304 (housing report optimization), the same six
tests and strict Clippy passed again. The older V29 fixture again matched all
four checkpoints, final fingerprint `8df298552b727c9f`. The executable returned
0 for `--help`, 1 for `--ticks 0` and 1 for `--save .`; both invalid
invocations printed errors to stderr without JSON on stdout.
