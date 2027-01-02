# AGENTS.md — Civic Foundry

Instructions for every coding agent working in this repository (OpenCode, Codex, Claude Code and others). Read this file in full before you change anything.

## Engineering doctrine

Do the hard, right thing. Reject workarounds, embrace the pain, and fix root causes. Caching, timeouts, limits, caps are a crutch until the code is fast.

Push to the limits of physics. On hot paths and scale, never accept the first working result. Compute hardware limits in bandwidth, cycles, cores, or frame time, iterate hard until near them, and keep only measured gains. Leave cold bugfixes simple.

## What this project is

Civic Foundry is a systems-heavy city, metropolitan and regional simulation. The game is written in Rust, in `engine/prism/`, and runs as WebAssembly in a browser page and an Electron Windows host. There are Python smoke tests and a transitional C++ mirror under `cpp/` that the game does not use. The simulation is **deterministic**: the same input must always produce the same future.

## Layout

| Path                       | What lives there                                                                       |
| -------------------------- | -------------------------------------------------------------------------------------- |
| `engine/prism/domain/`     | Saves, their old formats, and the types that the crates share                          |
| `engine/prism/world/`      | Ground, water, climate and geography                                                   |
| `engine/prism/city/`       | The simulation: `city/src/city/tick.rs` is one tick of a whole city                    |
| `engine/prism/game/`       | Tools, texts of panels and what the map shows, without a browser                       |
| `engine/prism/game/tests/played/` | Cities that are opened, damaged and played, against recorded results            |
| `engine/prism/web/`        | The page, its styles and WebGL                                                         |
| `engine/prism/art/`, `tools/` | Pictures: models for Blender, and drawn atlases                                     |
| `desktop/`                 | The Electron host for Windows                                                          |
| `tests/*.test.mjs`         | Tests of the build, the desktop host and repository rules (`node --test`)              |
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
| `cargo test -p prism-city <name>`               | Your inner loop, run in `engine/prism/`                                |
| `npm run prism:check`                           | Format, lints and all tests of the Rust game                           |
| `npm test`                                      | Tests of the build, the desktop host and repository rules              |
| `npm run lint`                                  | ESLint on the scripts                                                  |
| `npm run format`                                | Format the files your branch changed. **Only on a feature branch**: on `main` it reformats the whole previous PR |
| `npm run verify:fast`                           | Everything but Rust and the browser: format, lint, policies, Node tests |
| `npm run verify`                                | **Required gate before you report a task as done**: `verify:fast`, `prism:check`, assets and the build |
| `npm run verify:full`                           | Adds the browser smokes; needs Chromium (see `docs/TEST_MATRIX.md`)    |

## Rules you must not break

1. **Determinism.** Iterate in a stable, defined order (sorted IDs, never the order of a `HashMap` or `HashSet`, never wall-clock time). Take random numbers from the city's seeded streams, and `sin`, `cos`, `exp`, `log1p`, `atan2`, `hypot` and `pow` from `prism_domain::math`, because the standard library's differ between machines. When a change is meant to alter how cities develop, record `game/tests/futures.txt` again and say so in the PR; otherwise it must not change.
2. **One authority per piece of state.** `docs/ARCHITECTURE.md` names the system that owns each kind of state. Never create a second source of truth. Never write to another system's internal stores; go through its typed API.
3. **Layer boundaries.** Crates depend one way: `web` → `game` → `city` → `world` → `domain`. Never add a dependency the other way. `game` and `web` are presentation: they read the city and pass on what players do, and never create authoritative outcomes.
4. **Saves.** Never change what an existing save format or V-numbered version means. Do not raise the format by default: most new state is an optional field that is left out at its default and needs no bump. Raise it only when a rule in [`docs/SAVE_FORMAT.md`](docs/SAVE_FORMAT.md#when-the-save-format-may-go-up) requires it, and name that rule in the PR. A justified bump needs a reservation, a migration from the previous format in `engine/prism/domain/src/compat/`, and round-trip, corruption and continuation tests. Check IDs and references while loading; a save that contradicts itself is refused whole. Read the current format from `SAVE_FORMAT` in `engine/prism/domain/src/compat/city_save.rs`, not from prose docs, some of which are stale. V9 to V34 are frozen, load-only formats (V1 to V8 do not load); never add V35.
5. **Strict Rust.** Clippy runs with warnings as errors; never silence a lint you have not understood. No `unsafe` in `domain`, `world`, `city` or `game`. Do not `unwrap` anything that a save or a player can cause.
6. **Composition over inheritance.** No new mutable globals or singletons. Pass dependencies explicitly. Export only intentional public APIs.
7. **Test first.** For a behavior change, write the failing test, run it and see it fail for the right reason, then write the minimal code to pass, then run the broader gate. Tests assert observable behavior and invariants, not implementation details.
8. **No new dependencies, no new tooling, no Python formatter**, unless your task explicitly says so.
9. **Do not touch** `package-lock.json` (except the version fields in a release), `dist/`, `test-artifacts/`, `assets/` binaries, `.github/workflows/` or `cpp/` unless your task names them.
10. **Never commit generated output** (`dist/`, `coverage/`, `.tmp/` and so on; `npm run policy:check` enforces it) and never commit secrets.
11. **No TypeScript.** The game is Rust. Scripts are `.mjs` or Python.

## Mandatory roadmap claim

Before changing any roadmap implementation item, follow the five-digit claim protocol in [the canonical specification](docs/MASTER_SPEC_AND_ROADMAP.md#3-mandatory-five-digit-claim-protocol). Select exactly one AVAILABLE task, generate a unique public PIN from 10000–99999, publish a claim-only PR, and self-merge it if you have GitHub merge permission and satisfy the pre-merge checks and repository protections, at once and without waiting for CI; otherwise obtain authorized integration. Verify the exact task/PIN on main before creating an implementation branch. Include the task ID and PIN in every implementation PR and report, maintain the heartbeat, coordinate file overlap and save version reservations, and record evidence before requesting completion. Before merging, refresh main and check the task, PIN, scope, branch and claim-only diff; after merging, verify the exact claim and absence of conflicts on main. Use the merge queue when available. Read-only research is exempt. Opening and self-merging your own valid claim-only PR is explicitly authorized without separate approval. Standing owner authorization extends to implementation PRs and other in-scope repository PRs: agents may open, review, update and merge their own or another agent's PR without requesting separate human, orchestrator or integrator approval. Apply the autonomous merge policy below. Never bypass repository protection or allocate a conflicting save version. Use [the reusable agent prompt](docs/AGENT_IMPLEMENTATION_PROMPT.md).

## How a feature slice lands

[`docs/NEW_SYSTEMS.md`](docs/NEW_SYSTEMS.md) says where the parts of a new system go. Load the `civic-foundry-slice` skill for the full checklist. In short:

1. The rule in the module of `engine/prism/city` that owns the state, with a line in `City::SYSTEMS` (`city/src/city/tick.rs`) if it happens over time, and one in `edits!` (`city/src/city/edits.rs`) if a player does it.
2. A test of the rule, and of whatever must add up or match.
3. An edit that can fail checks everything first, or works on a copy, so that a refusal changes nothing.
4. Persistence, if the slice saves anything: an optional field by default, or a new save format only when [the rules](docs/SAVE_FORMAT.md#when-the-save-format-may-go-up) require it. A new format also needs a migration and a city in that format in `game/tests/saves/`.
5. UI exposure (panel or inspector) that only reads state.
6. Docs: `README.md`, `docs/ARCHITECTURE.md`, `docs/SAVE_FORMAT.md`, `docs/TESTING.md`, `docs/MASTER_SPEC_AND_ROADMAP.md`, and the glossary when new terms appear.
7. Leave the game version alone. `package.json`, `package-lock.json` and `GAME_VERSION` in `engine/prism/domain/src/compat/city_save.rs` change together, and only when the owner makes a release. The save format does not affect them.

## Git

- Work on a focused branch: `feature/…`, `fix/…`, `docs/…`, `chore/…`. Never commit to `main` directly.
- Commit messages: a short imperative subject (≤ 72 characters), a blank line, then a body that says what changed for the player or the system and why.
- Never force-push, never rewrite shared history, never skip hooks.
- Standing owner authorization: agents may create branches, commit, push, open/update/review PRs, resolve merge conflicts and merge claim, implementation, fix, documentation, maintenance and completion-record PRs within their authorized repository work. No separate per-PR permission is required; agents may self-merge or integrate another agent's PR after confirming ownership, scope and evidence. Do not merge drafts, unrelated/unreviewed work, failing or pending required checks (claim-only and [plan-only](docs/MASTER_SPEC_AND_ROADMAP.md#plan-only-pull-requests) PRs do not wait for CI), or unresolved conflicts. Refresh main and the PR, check the exact head SHA and current claim/save reservations, review the diff and verification evidence, satisfy all live GitHub protections and required reviews, then merge using a normal permitted method or merge queue. After merge, verify main contains the intended changes and update completion evidence through the normal PR workflow. If a mandatory review/check or permission is unavailable, report that specific blocker; do not bypass it. This authorization does not override explicit user instructions, expand task scope, permit direct pushes to main, change repository settings, or authorize destructive history operations.

## When you are a delegated worker

An orchestrator agent may have given you a narrow task. Then:

- **Stay inside the scope you were given.** If the task needs a change outside it, stop and report instead of widening it.
- **Do not guess.** If the brief is ambiguous, or the code contradicts the brief, say so in your report rather than inventing behavior.
- **Prove it.** Run the test file you touched, then `npm run verify`. Paste the real pass and fail counts. Never claim a pass you did not see.
- **Finish with this report:**

```text
STATUS: done | blocked | partial
CHANGED: <file paths, one per line>
TESTS: <command> -> <N passed, M failed>
VERIFY: npm run verify -> <pass | fail: first failing step>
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

`docs/PRISM_RUST.md` (what is where), `docs/ARCHITECTURE.md` (authority map), `docs/SAVE_FORMAT.md`, `docs/SIMULATION.md`, `docs/TESTING.md`, `docs/TEST_MATRIX.md`, `docs/ENGINEERING_STANDARDS.md`, `CONTRIBUTING.md`. When documents disagree, trust current code and fresh test evidence first.
