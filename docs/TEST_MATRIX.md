# Civic Foundry Test Matrix

This matrix is the canonical map from repository contracts to local commands and CI evidence. The workflows are `.github/workflows/ci.yml`, `desktop-windows.yml` (manual Windows packaging fallback) and `native-mirror.yml` (C++).

Since PRF-08, CI runs the same suites in parallel instead of in one sequential job: the game is built once and shared with the browser smokes and the Windows package, the play smoke's checks fan out over twelve shards (`CIVIC_PLAY_SHARD=i/n`; together they run every check once), and Rust format/lints and tests run beside the build. `acceptance`, `rust` and `package` are gate jobs over those parts. Claim/docs-only changes run only the fast lane, because they cannot change the game. Pull requests and main verify with the `ci` Cargo profile (thin LTO, parallel codegen); release tags build the shipped fat-LTO `release` profile.

## Commands

- `npm run verify:fast`: format, lint, policies and Node tests. Needs neither Rust nor a browser.
- `npm run verify`: adds the Rust checks, the drawn pictures and the build. Required before a change is done.
- `npm run verify:full`: adds the browser smokes. Needs Chromium and the Python packages below.

The dependency audit needs the network, so it is separate: `npm run security:audit`.

| Suite | Command | CI job |
| --- | --- | --- |
| Formatting of changed files | `npm run format:check` | `acceptance` |
| ESLint on scripts | `npm run lint` | `acceptance` |
| Repository policy | `npm run policy:check` | `acceptance` |
| Asset policy | `npm run assets:policy` | `acceptance` |
| Build, desktop host and repository rules | `npm test` | `acceptance` |
| Dependency audit | `npm run security:audit` | `acceptance` |
| Rust format, lints and tests, with played cities | `npm run prism:check` | `rust` |
| Drawn pictures | `npm run assets:check` | `acceptance` |
| Production build | `npm run build` | `acceptance` |
| Play, tools, businesses, saves and ticks on a thread | `npm run test:smoke` | `acceptance` |
| Housing, parcels, policies and projects | `python tests/smoke/rust_housing_smoke.py` | `acceptance` |
| Map tools, camera and drawing | `python tests/smoke/rust_map_smoke.py` | `acceptance` |
| Maps that ship with the game | `python tests/smoke/rust_maps_smoke.py` | `acceptance` |
| Road wear | `python tests/smoke/rust_pavement_smoke.py` | `acceptance` |
| The 3D view, on an emulated graphics card | `npm run build:view`, then `python tests/smoke/rust_view_smoke.py` | `acceptance` |
| Building in 3D in the game, on an emulated graphics card | `python tests/smoke/rust_solid_smoke.py` | `acceptance` |
| Distinct parcel overlays on both maps, live transit legends, and paused 3D pose reuse | `python tests/smoke/rust_render_regressions_smoke.py` | `acceptance` |
| Sprite sheets, pictures of a town and signals | `python tests/smoke/rust_pictures_smoke.py` | `acceptance` |
| Windows installer and its first start | `npm run desktop:dist`, then `node scripts/desktop-smoke.mjs release/win-unpacked/CivicFoundry.exe` | `Desktop Windows x64` |
| Desktop host on your machine | `npm run test:desktop:smoke` | none |
| C++ mirror | see [Native Engine](cpp/NATIVE_ENGINE.md) | `C++ mirror`, only when `cpp/` or its fixtures change |

## What the browser smokes need

Install JavaScript dependencies from the lockfile:

```bash
npm ci
```

Install the same Python browser/runtime dependencies used by CI:

```bash
python -m pip install playwright==1.55.0 Pillow==11.3.0
python -m playwright install chromium
```

On Linux CI, `python -m playwright install --with-deps chromium` also installs runner system dependencies. A normal developer machine should use the platform-appropriate Playwright installation documented by Playwright if Chromium dependencies are missing.

## Failure ownership

A failing required gate is evidence against the exact commit under test. Do not bypass or reclassify a failure as infrastructure without specific evidence. The workflow preserves `test-artifacts/` for seven days on failed acceptance runs when those artifacts exist. Native failures belong to the exact compiler/configuration lane that produced them and must be read before any completion claim.
