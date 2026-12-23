# KRN-04 / 74806: replay scenarios and fault recovery

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

The existing `scripts/audit-simulation-replay.mjs` now covers three deterministic scenarios and failures in command dispatch, system execution and invariant checking. The default remains `mixed-neighborhood` with an invariant fault and the existing `mixed-neighborhood-v1` fixture tag. Report schema 1 and its original recovery fields remain; scenario, observed fault details and final funding/line observations are additive.

## Scenario and failure contracts

All cases initialize independent 24 by 16 mixed neighborhoods with housing, businesses, utilities, a clinic and a bus line. Common parking, road construction/removal and fare commands remain. `service-stress` sets healthcare funding to 50% at tick 150, 150% at 350 and 100% at 750. `transit-disruption` disables the bus at 150, enables it at 350 and reverses its stop order at 650. Commands use the existing core and owner APIs; no simulation or save authority changes.

`--fault-stage command` injects through a registered command handler. `system` registers an audit-only system ordered after every existing system, and `invariant` uses the final audit invariant. The executed callback reports its actual stage. Every probe observes a one-unit treasury credit through the treasury API, queues a sentinel command, journals an event and draws from an audit RNG stream, then throws. The audit compares the full JSON save and runtime command/event/RNG snapshots with their pre-tick state. It also requires the fault latch to reject another step without mutation, reloads the rolled-back save and continues against an uninterrupted control.

The intentional command probe is a transient audit input: its restored pending command is checked in the failed runtime, then the recovery reload discards the instrumentation. This does not claim durable player command queues. Audit systems and invariants likewise disappear with that runtime. The script never reads or writes player saves.

Checkpoints cover cadence boundaries, commands before/after application, two scheduled save round trips, fault/recovery boundaries, every 1,000th tick and the final tick. Control and replay use different step batches. Canonical SHA-256 values summarize full-state equality, while a mismatch reports the first JSON Pointer difference and exits nonzero. `--ticks` remains bounded to 20,000; invalid, missing or duplicate options fail before simulation.

## Long-run evidence, 2026-12-18

All three commands below exited 0 on the current V30 code. Every checkpoint compared equal; both scheduled JSON round trips occurred at ticks 6,666 and 13,333. The treasury mutation, runtime rollback and fault latch checks passed in each run. Each final city retained two occupied buildings, 28 residents and two active transit vehicles; funding returned to 100% and the bus was enabled. The transit scenario retained its reversed stop order.

| Scenario | Seed | Executed fault stage | Attempted / restored tick | Matched checkpoints |
| --- | --- | --- | --- | --- |
| mixed-neighborhood | 73 | command | 10001 / 10000 | 44 |
| service-stress | 314 | system | 10000 / 9999 | 50 |
| transit-disruption | 2026 | invariant | 15000 / 14999 | 50 |

Final hashes:

- mixed-neighborhood: `f0f2da3e778c4fcf414f80a69b01b6aeb27a047a9719726223c14b186f565a1f`
- service-stress: `5fa8ea98cd5fde10dada8eae2dfa277c5d4f63b9439148ef39cd1805eee4601d`
- transit-disruption: `6f25a2151e556985dadf270357ce96218ecdac5e87a5c6b5047b14a3f4b5a41c`

```sh
node --experimental-strip-types scripts/audit-simulation-replay.mjs --scenario mixed-neighborhood --fault-stage command --seed 73 --ticks 20000 --fault-tick 10001
node --experimental-strip-types scripts/audit-simulation-replay.mjs --scenario service-stress --fault-stage system --seed 314 --ticks 20000 --fault-tick 10000
node --experimental-strip-types scripts/audit-simulation-replay.mjs --scenario transit-disruption --fault-stage invariant --seed 2026 --ticks 20000 --fault-tick 15000
```

## Automated coverage and limits

`tests/kernel-simulation.test.ts` covers all nine scenario/stage combinations, first/final fault ticks, interrupted service observations, funding recovery, stop reversal, repeated byte-identical reports, periodic checkpoints after tick 1,000 and malformed options. Existing default-invocation and horizon rejection tests remain. The first new integration run failed all 11 selected positive tests because the new options were unsupported; the periodic checkpoint test separately failed without its new checkpoint schedule.

Independent review approved the implementation with no findings and independently passed two boundary/CLI tests. The focused file passed 28 tests with no failures; the later nine-case rerun also passed after ensuring stage reporting comes from the executed callback.

Final `npm run verify:fast` passed on 2026-12-18: 1,501 tests passed, 0 failed, 5 configured skips, including all 28 tests in the focused file. Guard suites, formatting, lint, repository/architecture policy, production/test typechecks and asset policy passed. The verification process used the existing Blender Python 3.13 on its PATH. Production build and browser smokes were not run locally for this audit-only change.

These are bounded same-build synthetic replay and rollback checks, not a cross-version golden, arbitrary command-log importer, unbounded soak or proof for every map and fault. They do not establish native authority, renderer behavior or packaged recovery. KRN-02 journal/RNG changes and the PRF-04 reduction/soak harness remain separate claims. Save V30, production simulation code and dependencies are unchanged.
