# Save Format Reset Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** New saves carry `saveFormat: 1` instead of `saveVersion: 34`, and every V1–V34 city still loads and plays on identically.

**Architecture:** `src/save/save.ts` gains a thin format 1 wrapper around the existing V34 envelope. The V1–V34 chain is kept unchanged as the loader for old files. The policy check stops tying the game version to the save number.

**Tech Stack:** Strict TypeScript, Node test runner, Python Playwright smokes.

**Spec:** `docs/superpowers/specs/2026-12-22-save-version-reset-design.md`

## Global Constraints

- No new `.ts` files, dependencies or simulation behavior.
- City data in format 1 is exactly the V34 data: only `saveVersion` and `gameVersion` go, and `saveFormat` and `savedWith` are added.
- `serializeCoreV1`–`V34` and `hydrateCoreV1`–`V34` do not change.
- Game version is exactly `0.35.0` in `package.json` and both `package-lock.json` fields.
- Loading never depends on `savedWith`.
- Player text, exactly: `City saved at tick N.`, `City loaded at tick N.`, `Save city`, `This city was saved by a newer version of Civic Foundry.`

## Review Focus

- A file with both `saveFormat` and `saveVersion` is refused, never guessed at. (Task 1)
- `saveFormat` of `0`, `1.5`, `"1"` or `null` is refused, not treated as an old save. (Task 1)
- A missing or malformed `savedWith` still loads. (Task 1)
- A failed load leaves the running city and the stored save unchanged. (Task 2)
- A city from the older plain or compressed browser storage still loads, then saves as format 1. (Task 2)

---

### Task 1: Format 1 envelope

**Files:** Modify `src/save/save.ts`, `package.json`, `package-lock.json`; test `tests/save-v9.test.ts`, plus every test that relies on the live version.

**Interfaces (produces):**

- `GAME_VERSION = "0.35.0"`
- `type SaveFormat1 = Omit<SaveV34, "saveVersion" | "gameVersion"> & Readonly<{ saveFormat: 1; savedWith: string }>`
- `serializeCore(core: SimulationCore): SaveFormat1`
- `serializeLegacyCore(core: SimulationCore): SaveV34` (today's `serializeCore` body)
- `hydrateCore(input: unknown): SimulationCore`

- [ ] **Step 1: Write failing tests** in `tests/save-v9.test.ts`:
  - `format 1 holds exactly the V34 city data`: remove the two markers from each envelope and `deepEqual` the rest; `saveFormat === 1`; `savedWith === package.json version`; `saveVersion` and `gameVersion` absent.
  - `format 1 round-trips and continues identically`: grown city, save, load, `deepEqual` the re-save, then step both 200 ticks and compare again.
  - `a V34 city loads, saves as format 1 and continues identically`: the same, starting from `serializeLegacyCore`.
  - `format 1 refuses mixed, malformed and newer markers`: both markers throws `/both old and new save markers/`; `0`, `1.5`, `"1"`, `null` throw `/invalid save format/`; `2` throws the exact newer-version text.
  - `savedWith never affects loading`: missing, `7` and `"9.9.9"` all load.
- [ ] **Step 2: Run** `node --experimental-strip-types --test tests/save-v9.test.ts`. Expected: the new tests fail because `serializeLegacyCore` and `saveFormat` do not exist.
- [ ] **Step 3: Implement** the interfaces above. `hydrateCore` checks for an own `saveFormat` key first. With it, validate, drop `saveFormat` and `savedWith`, and pass the rest to `hydrateCoreV34` with V34 markers. Without it, call `hydrateCoreV34` as today. Set the package versions.
- [ ] **Step 4: Update existing tests.** Assertions about the live save become `saveFormat, 1`. Tests that forge or downgrade a V-numbered envelope build it with `serializeLegacyCore`. Do not loosen or delete an assertion.
- [ ] **Step 5: Run** `npm run typecheck`, `npm run typecheck:tests` and `npm test`. Expected: only the policy and message tests owned by Tasks 2 and 3 may still fail.
- [ ] **Step 6: Commit** `feat: write saves in format 1`.

### Task 2: Player messages

**Files:** Modify `src/ui/Hud.ts`, `src/app/GameApp.ts`; test `tests/audit-hardening.test.ts` and every file in `tests/smoke/` that matches `Saved V|Loaded V|saveVersion|gameVersion`.

**Interfaces (produces):** `formatSavedMessage(tick: number): string`, `formatLoadedMessage(tick: number): string`; `formatSaveTitle` is removed and the title is the constant `Save city`.

- [ ] **Step 1: Write failing tests:** `formatSavedMessage(42) === "City saved at tick 42."`, `formatLoadedMessage(42) === "City loaded at tick 42."`, and the source of `GameApp.ts` contains no `saveVersion`.
- [ ] **Step 2: Run** `node --experimental-strip-types --test tests/audit-hardening.test.ts`. Expected: FAIL on the old text.
- [ ] **Step 3: Implement**, removing `loadedSaveVersion` from `load()`.
- [ ] **Step 4: Update the smokes** to the new text and to `saveFormat == 1`. Extend `krn03_save_atomicity_smoke.py` with a `saveFormat: 2` file: the notice shows the newer-version text, and the stored save and running city are unchanged. Extend `phase6_smoke.py` with an old V34 save in plain storage that loads and then saves as format 1.
- [ ] **Step 5: Run** the focused test, `npm run build`, then those two smokes. Expected: PASS.
- [ ] **Step 6: Commit** `feat: drop version numbers from save messages`.

### Task 3: Policy check and reservations

**Files:** Modify `scripts/repository-policy.mjs`, `docs/SAVE_VERSION_RESERVATIONS.json`; test `tests/repository_policy.test.ts`; check `scripts/audit-simulation-replay.mjs`, `scripts/benchmark-simulation.mjs` and `scripts/perf/memory-save-budgets.mjs` for the live version.

**Interfaces (produces):** registry schema 2, `{ schemaVersion: 2, baselineFormat: 1, allocations: [], legacyAllocations: [<the V31–V34 entries, unchanged>] }`. An allocation is `{ format, taskId, pin, branch, state, rule, reason }` with `rule` equal to `1` or `2`.

- [ ] **Step 1: Write failing tests:** the baseline registry passes; `savedWith` different from the package version fails; an allocation with a missing rule, `3` or `"1"` fails; format 2 reserved with an active claim passes; format 3 fails as out of sequence; two live reservations fail; missing or altered `legacyAllocations` versions (must be exactly 31–34, landed) fail.
- [ ] **Step 2: Run** `node --experimental-strip-types --test tests/repository_policy.test.ts`. Expected: FAIL on schema 2.
- [ ] **Step 3: Implement**, keeping the existing claim, sequence and duplicate checks but reading `saveFormat`.
- [ ] **Step 4: Run** the focused test and `npm run policy:check`. Expected: PASS.
- [ ] **Step 5: Commit** `chore: check save format reservations against the bump rules`.

### Task 4: Docs and full verification

**Files:** Modify `AGENTS.md`, `CONTRIBUTING.md`, `README.md`, `docs/SAVE_FORMAT.md`, `docs/ARCHITECTURE.md`, `docs/TESTING.md`, `docs/KRN01_ENTITY_COUNTERS.md`, `docs/MASTER_SPEC_AND_ROADMAP.md`, `docs/wiki/Glossary.md`, `docs/wiki/Save-Format-Determinism-and-Replay.md`, `.opencode/skills/civic-foundry-slice/SKILL.md`.

- [ ] **Step 1:** Describe format 1 and call V1–V34 old formats that still load. State that the game version rises only when the owner makes a release. Replace the `0.<save>.0-<slug>` rule.
- [ ] **Step 2: Run** `npm run verify`, then `npm run verify:full` with Chromium. Record the real counts.
- [ ] **Step 3:** Commit and open the PR with that evidence.
