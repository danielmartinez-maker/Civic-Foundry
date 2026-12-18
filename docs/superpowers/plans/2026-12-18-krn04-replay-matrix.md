# KRN-04 / 74806 implementation plan

**Goal:** Complete remaining replay scenarios, longer soak coverage and broader fault injection in the existing audit.

**Spec:** `docs/superpowers/specs/2026-12-18-krn04-replay-matrix-design.md`.

**Architecture:** Extend `scripts/audit-simulation-replay.mjs` through existing core/owner APIs. Keep deterministic checkpoint comparison and reload continuation. Tests stay in `tests/kernel-simulation.test.ts`; evidence goes to `docs/KRN04_REPLAY_MATRIX.md` and the existing KRN-04 testing section.

**Constraints:** No simulation owner changes, save versions, dependencies, new tooling or TypeScript files. Preserve KRN-02 and PRF-04 claimed files and behavior. Review malformed CLI values, boundary ticks, actual phase execution, treasury/queue/event/RNG rollback, and failure-latch handling.

- [x] Write and run failing CLI integration tests for the nine scenario/stage combinations, first/final fault ticks and invalid options.
- [x] Extend scenario commands, probe registration and report observations. Preserve default fixture and recovery fields; add 1,000-tick checkpoints.
- [x] Run focused tests and repeated reports; resolve any failures within the audit scope.
- [x] Run three 20,000-tick audits, one per scenario covering the three fault stages. Record exact checkpoint counts, final hashes, recovery and limitations in the canonical evidence doc.
- [x] Run formatting and `npm run verify:fast`, review the diff, record REVIEW, then open the implementation PR.
- [x] Merge after CI/protection gates, verify main and publish the completion record before WLD-01 implementation.

## Verification evidence

Focused file: 28 passed, 0 failed. Three 20,000-tick audits: 44, 50 and 50 matched checkpoints with command, system and invariant recovery respectively. Independent review: approve, no findings; two tests independently passed. Final verify:fast: 1,501 passed, 0 failed, 5 configured skips. No production simulation, save version or dependency changes.

## Integration evidence

Implementation #496 merged at `5b7640bf67fead9311695cd271d95c31e1182d38` after all four checks passed on `ca62d8f5493f2f311fb7912c087bf54a951e0690`. All seven implementation blobs match main. Post-merge recovery boundary and repeated-report checks: 2 passed, 0 failed. Completion recorded through the normal PR workflow before WLD-01 implementation.
