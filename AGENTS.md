# AGENTS.md — Civic Foundry

Instructions for every coding agent working in this repository (OpenCode, Codex, Claude Code and others). Read this file in full before you change anything.

## What this project is

Civic Foundry is a systems-heavy city, metropolitan and regional simulation. The game that players run is written in Rust, in `engine/prism/`, as WebAssembly in a browser page and an Electron Windows host. The strict TypeScript simulation under `src/`, with a PixiJS 8 renderer, is the reference that it is compared with. There are Python smoke tests and a transitional C++ mirror under `cpp/`. The simulation is **deterministic**: the same input must always produce the same future.

## Layout

| Path                       | What lives there                                                                       |
| -------------------------- | -------------------------------------------------------------------------------------- |
| `engine/prism/`            | The game in Rust: `domain`, `world`, `city`, `game` and `web`. [What is where](docs/PRISM_RUST.md) |
| `src/simulation/`          | Reference simulation systems; `core/SimulationCore.ts` composes them               |
| `src/world/`               | Physical world: terrain, hydrology, geography                                          |
| `src/save/`                | Save envelopes and migrations (`save.ts` chains every version; `saveV9.ts` holds V10+) |
| `src/data/`                | Static data and tuning tables                                                          |
| `src/rendering/`           | Presentation only; it reads simulation state                                           |
| `src/ui/`, `src/app/`      | HUD, panels, inspector, tools, app wiring                                              |
| `tests/*.test.ts`          | Node test suite (`node --test`)                                                        |
| `tests/smoke/*.py`         | Browser and visual smoke tests (Chromium)                                              |
| `scripts/`                 | Build, policy and verification scripts                                                 |
| `docs/`                    | Canonical docs; master specification holds the roadmap and claim register                            |
| `docs/superpowers/`        | Historical specs and plans (never treat them as proof of what is implemented)          |
| `cpp/`, `scripts/cpp/`     | C++ mirror that the game does not load                                                 |
| `.opencode/skills/`        | Workflow skills for agents (see "Skills" below)                                        |

## Commands

Node 22+, Python 3 and Rust ([rustup](https://rustup.rs) fetches the right version). Run `npm ci` once per checkout or worktree.

| Command                                         | Use                                                                    |
| ----------------------------------------------- | ---------------------------------------------------------------------- |
| `node --experimental-strip-types --test tests/<file>.test.ts` | Run one test file (your inner loop)                      |
| `npm test`                                      | The whole Node suite                                                   |
| `npm run typecheck && npm run typecheck:tests`  | Production and test typecheck                                          |
| `npm run lint`                                  | ESLint on `src` and `tests`                                            |
| `npm run format`                                | Format the files your branch changed. **Only on a feature branch**: on `main` it reformats the whole previous PR |
| `npm run verify:fast`                           | **Required gate before you report a task as done**                     |
| `npm run verify`                                | `verify:fast` + asset check + production build                         |
| `npm run prism:test`                            | Rust checks, and Rust against the TypeScript reference (over 20 minutes) |
| `npm run build:typescript`                      | Puts the TypeScript reference in `dist/`, for the older smokes         |
| `npm run verify:full`                           | Adds the browser smokes; needs Chromium (see `docs/TEST_MATRIX.md`)    |

## Rules you must not break

Players get the Rust game. A gameplay change goes into `engine/prism/` **and** into the TypeScript reference, and `npm run prism:test` must show that both agree. A change in only one of them fails CI. The rules below hold for both.

1. **Determinism.** Iterate in a stable, defined order (sorted IDs, never `Object.keys` order on data that came from user input, never `Math.random`, never wall-clock time). Use the kernel's seeded RNG streams.
2. **One authority per piece of state.** `docs/ARCHITECTURE.md` names the system that owns each kind of state. Never create a second source of truth. Never write to another system's internal stores; go through its typed API.
3. **Layer boundaries (`npm run architecture:check` enforces them).** `simulation` and `world` never import `app`, `ui` or `rendering`. `save` and `data` never import `app` or `ui`. `rendering` never imports `app` or `ui`. Rendering and UI are presentation only: they never create authoritative outcomes.
4. **Saves.** Never change what an existing save format or V-numbered version means. Do not raise the format by default: most new state is an optional field that is left out at its default and needs no bump. Raise it only when a rule in [`docs/SAVE_FORMAT.md`](docs/SAVE_FORMAT.md#when-the-save-format-may-go-up) requires it, and name that rule in the PR. A justified bump needs a reservation, a new envelope type and a migration from the previous format in `src/save/save.ts`, and round-trip, corruption and continuation tests. Validate IDs and references during hydration **before** you commit candidate state; a failed hydration must leave no partial state. Read the current format from `SAVE_FORMAT` in `src/save/save.ts`, not from prose docs, some of which are stale. V1 to V34 are frozen, load-only formats; never add V35.
5. **Strict TypeScript.** `strict`, `noUncheckedIndexedAccess` and `exactOptionalPropertyTypes` are on. No `any`, no `@ts-ignore`, no non-null assertions to silence an error you have not understood.
6. **Composition over inheritance.** No new mutable globals or singletons. Pass dependencies explicitly. Export only intentional public APIs.
7. **Test first.** For a behavior change, write the failing test, run it and see it fail for the right reason, then write the minimal code to pass, then run the broader gate. Tests assert observable behavior and invariants, not implementation details.
8. **No new dependencies, no new tooling, no Python formatter**, unless your task explicitly says so.
9. **Do not touch** `package-lock.json` (except the version fields in a release), `dist/`, `test-artifacts/`, `assets/` binaries, `.github/workflows/` or `cpp/` unless your task names them.
10. **Never commit generated output** (`dist/`, `coverage/`, `.tmp/` and so on; `npm run policy:check` enforces it) and never commit secrets.
11. **No new TypeScript files.** `cpp:ts-count:guard` (part of `verify:fast`) requires the count of tracked `.ts` files to only fall during the C++ migration. Put new code and tests in existing `.ts` files; never weaken the guard or edit its ledger/baseline. Non-TS files (JSON fixtures, `.mjs` scripts, Markdown) are fine.

## Mandatory roadmap claim

Before changing any roadmap implementation item, follow the five-digit claim protocol in [the canonical specification](docs/MASTER_SPEC_AND_ROADMAP.md#3-mandatory-five-digit-claim-protocol). Select exactly one AVAILABLE task, generate a unique public PIN from 10000–99999, publish a claim-only PR, and self-merge it if you have GitHub merge permission and satisfy the pre-merge checks, required CI and repository protections; otherwise obtain authorized integration. Verify the exact task/PIN on main before creating an implementation branch. Include the task ID and PIN in every implementation PR and report, maintain the heartbeat, coordinate file overlap and save version reservations, and record evidence before requesting completion. Before merging, refresh main and check the task, PIN, scope, branch and claim-only diff; after merging, verify the exact claim and absence of conflicts on main. Use the merge queue when available. Read-only research is exempt. Opening and self-merging your own valid claim-only PR is explicitly authorized without separate approval. Standing owner authorization extends to implementation PRs and other in-scope repository PRs: agents may open, review, update and merge their own or another agent's PR without requesting separate human, orchestrator or integrator approval. Apply the autonomous merge policy below. Never bypass repository protection or allocate a conflicting save version. Use [the reusable agent prompt](docs/AGENT_IMPLEMENTATION_PROMPT.md).

## How a feature slice lands

Recent slices (for example `git show 1bc1a6b9 --stat`) follow the same shape. Load the `civic-foundry-slice` skill for the full checklist. In short:

1. Simulation change in the owning system, wired through `SimulationCore` / `SimulationCoreBase`.
2. A kernel invariant when the slice adds a conservation or matching rule.
3. Transaction checkpoint capture (`AuthoritativeTransactionCheckpoint.ts`) for any new authoritative state.
4. Persistence, if the slice saves anything: an optional field by default, or a new save format only when [the rules](docs/SAVE_FORMAT.md#when-the-save-format-may-go-up) require it. A new format also needs a migration and updated format expectations in the save tests and the Python smokes.
5. UI exposure (panel or inspector) that only reads state.
6. Docs: `README.md`, `docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md`, `docs/TESTING.md`, `docs/MASTER_SPEC_AND_ROADMAP.md`, and the glossary when new terms appear.
7. Leave the game version alone. `package.json`, `package-lock.json` and `GAME_VERSION` in `src/save/save.ts` change together, and only when the owner makes a release. The save format does not affect them.

## Git

- Work on a focused branch: `feature/…`, `fix/…`, `docs/…`, `chore/…`. Never commit to `main` directly.
- Commit messages: a short imperative subject (≤ 72 characters), a blank line, then a body that says what changed for the player or the system and why.
- Never force-push, never rewrite shared history, never skip hooks.
- Standing owner authorization: agents may create branches, commit, push, open/update/review PRs, resolve merge conflicts and merge claim, implementation, fix, documentation, maintenance and completion-record PRs within their authorized repository work. No separate per-PR permission is required; agents may self-merge or integrate another agent's PR after confirming ownership, scope and evidence. Do not merge drafts, unrelated/unreviewed work, failing or pending required checks, or unresolved conflicts. Refresh main and the PR, check the exact head SHA and current claim/save reservations, review the diff and verification evidence, satisfy all live GitHub protections and required reviews, then merge using a normal permitted method or merge queue. After merge, verify main contains the intended changes and update completion evidence through the normal PR workflow. If a mandatory review/check or permission is unavailable, report that specific blocker; do not bypass it. This authorization does not override explicit user instructions, expand task scope, permit direct pushes to main, change repository settings, or authorize destructive history operations.

## When you are a delegated worker

An orchestrator agent may have given you a narrow task. Then:

- **Stay inside the scope you were given.** If the task needs a change outside it, stop and report instead of widening it.
- **Do not guess.** If the brief is ambiguous, or the code contradicts the brief, say so in your report rather than inventing behavior.
- **Prove it.** Run the test file you touched, then `npm run verify:fast`. Paste the real pass and fail counts. Never claim a pass you did not see.
- **Finish with this report:**

```text
STATUS: done | blocked | partial
CHANGED: <file paths, one per line>
TESTS: <command> -> <N passed, M failed>
VERIFY: npm run verify:fast -> <pass | fail: first failing step>
NOTES: <decisions, open questions, anything the reviewer must check>
```

## Skills

Skills live in `.opencode/skills/<name>/SKILL.md`. Load one with the skill tool when its trigger applies. A reference such as `superpowers:test-driven-development` means the skill `test-driven-development`.

| Skill                            | Load it when                                                    |
| -------------------------------- | --------------------------------------------------------------- |
| `civic-foundry-slice`            | You add or change simulation behavior, saved state or a slice   |
| `test-driven-development`        | You write any production code                                   |
| `systematic-debugging`           | A test fails or behavior is wrong, before you propose a fix     |
| `verification-before-completion` | You are about to say the work is done                           |
| `receiving-code-review`          | You are given review findings to address                        |

## Where to read more

`docs/ARCHITECTURE.md` (authority map), `docs/SAVE_FORMAT.md`, `docs/SIMULATION.md`, `docs/TESTING.md`, `docs/TEST_MATRIX.md`, `docs/ENGINEERING_STANDARDS.md`, `CONTRIBUTING.md`. When documents disagree, trust current code and fresh test evidence first.
