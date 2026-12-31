# Contributing to Civic Foundry

Civic Foundry uses focused branches around `main`, Rust, deterministic simulation contracts, and automated repository gates. Changes should preserve system authority and remain independently reviewable.

## Setup

Use Node.js 22 or newer, Python 3 and Rust ([rustup](https://rustup.rs) fetches the right version).

```bash
npm ci
npm run verify
```

While you work on the game, run `cargo test` in `engine/prism/`. The full portable acceptance gate is:

```bash
npm run verify:full
```

Browser and visual smoke tests require the Python packages and Chromium setup documented in `docs/TEST_MATRIX.md` and used by `.github/workflows/ci.yml`.

## Branches and commits

Create a focused branch from the correct integration base. Prefer purpose-first names such as:

- `feature/...`
- `fix/...`
- `design/...`
- `docs/...`
- `chore/...`
- `archive/...`

Do not invent or reuse phase numbers when the number no longer matches the canonical roadmap. Branch names are metadata and must not imply that a target architecture is current runtime authority. Temporary profiling, synchronization, RED/GREEN gate, and backup branches must be explicitly classified before cleanup.

Do not mix unrelated gameplay, tooling, documentation, and refactor work in one change.

Use small Conventional Commit messages, for example:

- `feat: add parcel frontage query`
- `fix: preserve save v8 migration order`
- `test: enforce rendering authority boundary`
- `chore: pin engineering toolchain`

Link pull requests to the relevant issue, design, or implementation plan when one exists. Every merge requires substantive diff review and green required CI. Only claim-only and [plan-only](docs/MASTER_SPEC_AND_ROADMAP.md#plan-only-pull-requests) pull requests merge without waiting for CI. Under the owner's standing autonomous integration authorization in AGENTS.md, agents may merge their own or other agents' valid in-scope PRs without separate human approval, including claim and implementation PRs. Mandatory GitHub reviews and protections still apply. Do not merge a draft, bypass a failing/pending required gate that applies, or integrate conflicting or unverified work.

## Required verification

Run `npm run verify` before you ask for a review, and `npm run verify:full` when Chromium is there. [The test matrix](docs/TEST_MATRIX.md) lists the commands and where CI runs them. Only the Windows installer and the C++ mirror need another platform.

A CI failure should ordinarily be reproducible through one of these documented commands. Do not classify a failed gate as infrastructure without specific evidence.

## Main branch safety

Target repository policy for `main` is:

- pull requests required;
- the canonical `acceptance` CI job required;
- direct pushes disabled except explicit emergency/admin override;
- stale approvals dismissed after material changes;
- branch up-to-date before merge where practical;
- force pushes disabled;
- branch deletion disabled;
- at least one review required while the project has a single primary owner;
- merge method standardized by repository policy.

Source policy can document and test these expectations, but GitHub branch protection/rulesets are administrative state. Never claim this policy is enabled unless GitHub reports it enabled. See `docs/repository/MAIN_BRANCH_PROTECTION.md`.

## Architecture rules

Respect the authority model documented in `docs/ARCHITECTURE.md`.

- Every kind of state has one owner. The [map of owners](docs/ARCHITECTURE.md) and [where they are in the code](docs/PRISM_RUST.md) come first.
- The save format is `SAVE_FORMAT` in `engine/prism/domain/src/compat/city_save.rs`. Never repurpose an existing format or V-numbered version. Raise it only when [the save format rules](docs/SAVE_FORMAT.md#when-the-save-format-may-go-up) require it.
- Panels and pictures read the city and must not manufacture simulation outcomes.
- Crates in `engine/prism/` depend one way: `web` → `game` → `city` → `world` → `domain`.
- The C++ mirror in `cpp/` re-encodes and hashes snapshots; the game does not load it. Do not extend it.
- Prefer composition, narrow interfaces, and explicit dependency passing over deep inheritance or new mutable globals.
- Keep internal helpers private to their module/domain unless they are an intentional public API.
- Do not change save ownership, canonical identity, or system authority as an incidental part of another feature.

Significant changes to module boundaries, persistence ownership, build architecture, asset authority, or public APIs require an ADR or design/RFC before implementation.

## Tests and TDD

Behavior changes and bug fixes are test-first: add a focused failing test, verify the expected failure, implement the minimum change, then run the broader gate. Tests should assert real behavior rather than implementation details.

Use the appropriate class:

- unit tests for deterministic logic and utilities;
- invariant tests for conservation and reference integrity;
- integration tests for subsystem contracts and persistence;
- migration/replay tests for authoritative continuation;
- browser/functional tests for compiled playable flows;
- visual smoke tests for presentation regressions;
- benchmarks for measured performance budgets;
- repository/architecture policy tests for engineering contracts.

[Testing](docs/TESTING.md) says where each kind of test goes.

## Formatting

`npm run format:check` covers every supported text file changed relative to the integration base. JavaScript/MJS, JSON, and YAML use Prettier. Markdown uses a deterministic trailing-whitespace/final-newline contract so large historical tables are not reformatted solely for column alignment. Generated/build outputs are excluded.

Run:

```bash
npm run format
```

only to format files changed in the current tranche.

## Assets and generated outputs

Generated runtime assets belong in `dist/` and are never authoritative source files. The deterministic `assets/source/*.svg` sheet contracts are intentionally tracked. Do not commit new raw raster textures, audio, video, or 3D-model binaries under `assets/`. Approved large source binaries require Git LFS and architectural review.

Repository policy also rejects tracked build/cache/evidence directories such as `dist/`, Rust `target/`, coverage, Playwright reports, test artifacts, and common caches. Tracked binary files over 5 MiB are rejected by the general repository gate; the existing asset policy remains stricter for asset binaries.

## Dependencies and supply chain

Preserve `package-lock.json` determinism and install with `npm ci`. Remove a dependency only after usage search and verification. Major framework/runtime upgrades belong in dedicated tranches unless a security issue makes the upgrade necessary for repository health.

GitHub Actions use explicit stable versions. Changes to workflow actions should be justified by runner compatibility, security, or a concrete maintenance requirement.

## Performance

Profile before optimizing. In measured hot paths, avoid unnecessary per-frame/per-tick allocations and repeated global scans. Prefer cached indexes, reusable buffers, preallocated structures, or typed arrays when benchmarks demonstrate a benefit. Performance work must retain deterministic behavior.

## Review

Review for correctness, determinism, save compatibility, architecture, performance implications, tests, repository policy, and scope. Comments should explain rationale, constraints, workarounds, or non-obvious algorithms rather than restating the code.
