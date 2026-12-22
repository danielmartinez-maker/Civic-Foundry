---
name: civic-foundry-slice
description: Use when adding or changing Civic Foundry simulation behavior, authoritative state, save data, or landing a roadmap slice (for example "Phase 8 slice 2"). Gives the checklist of files and tests a slice must touch so nothing is missed.
---

# Landing a Civic Foundry slice

A slice is one reviewable step of the roadmap in `docs/MASTER_SPEC_AND_ROADMAP.md`. Use the latest slice commit as your template: `git log --oneline -5`, then `git show <sha> --stat` and `git show <sha> -- <file>`.

## 0. Before you write code

- Read the owning system's section in `docs/ARCHITECTURE.md`. Name the **one** system that will own the new state.
- Read the current save version and game version from `serializeCore` in `src/save/save.ts`. Call them `N` and `0.N.0-<slug>`. Keep both unless `docs/SAVE_FORMAT.md` ("When the save version may go up") requires a bump; only then are the new ones `N+1` and `0.(N+1).0-<newslug>`.
- Write down the invariant the slice must keep (for example "household members equal housed residents").

## 1. Tests first (RED)

Add focused tests in the most relevant `tests/*.test.ts` file (search for neighbouring behavior with `grep -l`). Cover:

- the new behavior through the public `SimulationCore` API (`new SimulationCore({ width, height, seed })`, `core.step(n)`);
- determinism: two cores with the same seed and inputs reach deep-equal snapshots;
- the invariant, after several steps;
- save round-trip: `hydrateCore(structuredClone(serializeCore(core)))` serializes back to the same save;
- migration: a save without the new state (or an `N` save, after a bump) hydrates into valid state;
- corruption: malformed new fields throw during hydration and leave nothing half-applied;
- continuation: save → load → step equals stepping the original.

Run each new test and watch it fail for the reason you expect.

## 2. Simulation (GREEN)

- Implement inside the owning system under `src/simulation/<domain>/`. Expose `snapshot()` and `restore()` with plain serializable data.
- Wire it in `src/simulation/core/SimulationCoreBase.ts` and `SimulationCore.ts` in a fixed, documented tick order.
- Register any new kernel invariant with `this.kernel.invariants.register(...)` in `SimulationCoreBase.ts`.
- Add capture and restore of the new state to `captureAuthoritativeTransactionCheckpoint` and `restoreAuthoritativeTransactionCheckpoint` in `src/simulation/core/AuthoritativeTransactionCheckpoint.ts`.
- Stable ordering everywhere: sort by ID before iterating; use kernel RNG streams; no `Math.random`, no `Date.now`.

## 3. Persistence

Skip this if the slice saves nothing. By default, add an optional field: leave it out of the save at its default, document what a missing field means, and validate it before restoring. Do not touch the save version or `package.json`.

Only when the save version rules require a bump, name the rule in the PR and:

- In `src/save/saveV9.ts`: add `SaveV<N+1>` (`Omit<SaveV<N>, "saveVersion" | "gameVersion">` plus the new field), `serializeCoreV<N+1>(core, base = serializeCoreV<N>(core))` and `hydrateCoreV<N+1>(input)`. Hydrate migrates older input through `hydrateCoreV<N>` and then derives the new state; for current-version input it validates every new field **before** restoring it.
- In `src/save/save.ts`: import, re-export, and make `serializeCore` and `hydrateCore` end with the new version.
- Update every test that asserts the latest version (`grep -rn "saveVersion, N\b\|0.N.0-" tests`) and the Python smokes (`grep -rn "== N" tests/smoke`).
- `package.json` `version` becomes `0.(N+1).0-<newslug>`; update the two matching version fields at the top of `package-lock.json` by hand (do not run `npm install`).

## 4. Presentation

Show the new state in the relevant panel under `src/ui/` (for example `LandHousingPanel.ts`, `Inspector.ts`). UI reads state only. Rendering never decides outcomes.

## 5. Docs

Update, in the style of the previous slice:

- `README.md` (feature list; the save version only if it changed);
- `docs/ARCHITECTURE.md` (owner, tick order, invariant, checkpoint);
- `docs/SAVE_FORMAT.md` (new fields, what a missing field means, any new version and its migration);
- `docs/TESTING.md` (new contracts);
- `docs/MASTER_SPEC_AND_ROADMAP.md` (slice status, known gaps);
- `docs/wiki/Glossary.md` for new terms.

## 6. Verify

```bash
node --experimental-strip-types --test tests/<your-file>.test.ts
npm run format
npm run verify:fast
```

All of it must pass. Report the real counts. If `verify:full` can run (Chromium installed), run it too; otherwise say it was not run.
