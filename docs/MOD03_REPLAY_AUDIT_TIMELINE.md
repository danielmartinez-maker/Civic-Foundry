# Developer replay audit timeline

Add `--timeline json` to the existing replay audit:

```sh
node --experimental-strip-types scripts/audit-simulation-replay.mjs --scenario transit-disruption --ticks 700 --fault-tick 650 --fault-stage system --timeline json
```

The usual report is unchanged when the option is omitted. With the option,
`timeline.schemaVersion` is 1 and `timeline.entries` gives ordered evidence.
Each entry has a one-based sequence and a logical tick. A rollback entry is
placed at the attempted tick, with the earlier restored tick recorded separately.

- `rollback-verified`: injected fault was observed, rollback verified, and the
  saved state successfully rehydrated.
- `checkpoint`: control and replay saves matched, with the existing phase and
  checkpoint digest.
- `command-executed`: the scenario command returned successfully on both
  cities. Its immediately following command checkpoint verifies their outcomes.

This reports the audit fixture, not a full game-event feed. It includes neither
the rolled-back sentinel nor every simulation event, and does not change
simulation, runtime scheduling, or saves. In-game replay and sandbox controls
are outside this slice.
