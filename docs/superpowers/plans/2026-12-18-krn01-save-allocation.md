# KRN-01 / 71746 implementation plan

**Goal:** Close the remaining owner-scoped identifier and save allocation policy gap.

**Architecture:** Extend the existing repository policy gate. Compare a reviewed allocation record with the live save envelope and exact roadmap claims; keep simulation owners and persisted state unchanged.

**Tech stack:** Existing Node, TypeScript tests and JSON. No dependencies or new tooling.

**Spec:** `docs/superpowers/specs/2026-12-18-krn01-save-allocation-design.md`

## Constraints and review focus

Preserve all existing save meanings, owner-local counters and other claims. Cover malformed JSON shapes, conflicting versions, wrong claim identity, release/history transitions and unallocated serializer changes. No new TypeScript files, dependencies or native edits.

## Task 1: Checked allocation contract

- [x] Add behavioral tests in `tests/repository_policy.test.ts` for `inspectSaveAllocationPolicy(registry, envelope, packageVersion, roadmap): string[]`, including valid baseline, next reservation, landed advance, release, archive and rejection cases.
- [x] Run `node --experimental-strip-types --test tests/repository_policy.test.ts` and observe the missing export fail.
- [x] Implement the checker in `scripts/repository-policy.mjs`; integrate it into `runRepositoryPolicy` using a small seeded live core and the public serializer. Add the baseline allocation record.
- [x] Run focused tests and policy check. Extend tests first if review exposes a missed failure mode.

## Task 2: Policy and evidence

- [x] Document canonical versus compatibility IDs, owner APIs, reference validation, reservation lifecycle and integration procedure in the existing KRN-01, architecture and save docs. Add testing evidence to `docs/TESTING.md` without editing BUG-07 sections.
- [x] Run existing counter regression tests, format changed files and run `npm run verify:fast`.
- [x] Review the complete diff, record KRN-01 / PIN 71746 as REVIEW, and open an implementation PR with real evidence.
- [x] After CI and review gates pass, merge, verify main, and publish a completion-record PR before moving to KRN-04.

## Review evidence

Both independent review findings were reproduced and fixed: explicit TypeScript stripping for the live serializer process, and canonical-section/fence-aware claim parsing. Focused 43 passed, 0 failed. verify:fast 1,487 passed, 0 failed, 5 configured skips on 2026-12-18. No deferred review findings.

## Integration evidence

Implementation #492 merged at `326150e5bd4a8e571f9823962265f2182e19ae0a` on 2026-12-18 after all four CI checks passed on exact head `88dcb1b52dea5579b0a49456d415a42ff8202c05`. Verified nine implementation blobs on main and preserved the current KRN-01 claim and BUG-07 completion. Focused suite rerun on merged code: 43 passed, 0 failed. Completion record published through the normal PR workflow.
