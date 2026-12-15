# Civic Foundry Test Matrix

This matrix is the canonical map from repository contracts to local commands and CI evidence. The single permanent workflow is `.github/workflows/ci.yml`.

## Verification tiers

- **Tier 1 — Fast:** `npm run verify:fast`. Portable inner-loop gate. It does not require Chromium or the Python rasterizer runtime.
- **Tier 2 — Full portable:** `npm run verify:full`. Runs the complete portable TypeScript/browser acceptance contract, including build and browser/visual smoke tests. It requires the Python packages and Chromium installed by CI.
- **Tier 3 — Platform / native:** Windows packaging or launch checks, GitHub branch/ruleset administration, and the Stack 0 C++ migration gates that require MSVC, Clang sanitizers, vcpkg, or a native Node addon.

`npm run verify` remains a compatibility command for existing branches and plans. It runs Tier 1 plus deterministic asset-source validation and the production build. New TypeScript/browser completion evidence should use `verify:full` when the required browser runtime is available. Native migration completion additionally requires the `native-msvc` and `native-clang-sanitized` CI jobs.

The network-backed dependency audit is intentionally separate from `verify:fast` so the inner loop remains usable offline. CI runs `npm run security:audit` before the expensive browser setup; the same command reproduces that supply-chain check locally when npm registry access is available.

## Suite matrix

| Suite | Command | CI job / step | Runtime class | Required? | Platform | Owner domain |
| --- | --- | --- | --- | --- | --- | --- |
| Formatting | `npm run format:check` | `acceptance` / Fast verification | Fast | Yes | Portable | Repository |
| ESLint | `npm run lint` | `acceptance` / Fast verification | Fast | Yes | Portable | Repository / TypeScript |
| Repository policy | `npm run policy:check` | `acceptance` / Fast verification | Fast | Yes | Portable | Repository |
| Architecture firewall | `npm run architecture:check` | `acceptance` / Fast verification | Fast | Yes | Portable | Architecture |
| Production TypeScript | `npm run typecheck` | `acceptance` / Fast verification | Fast | Yes | Portable | Production TypeScript |
| Test TypeScript | `npm run typecheck:tests` | `acceptance` / Fast verification | Fast | Yes | Portable | Test architecture |
| Node unit/integration/invariant/persistence tests | `npm test` | `acceptance` / Fast verification | Fast/medium | Yes | Portable | All simulation domains |
| Native shadow adapter unit tests | `node --experimental-strip-types --test tests/native-engine-bridge.test.ts` | `acceptance` through `npm test`; repeated in `native-msvc` | Fast/native seam | Yes | Portable | Migration bridge |
| Asset repository policy | `npm run assets:policy` | `acceptance` / Fast verification | Fast | Yes | Portable | Assets / repository |
| Dependency security audit | `npm run security:audit` | `acceptance` / Dependency security audit | Network-backed | Yes in CI | Portable + npm registry | Supply chain |
| Deterministic atlas source validation | `npm run assets:check` | `acceptance` / Asset source validation | Medium | Yes | Portable + Python/Pillow | Assets |
| Production build | `npm run build` | `acceptance` / Production build | Medium | Yes | Portable | Build / presentation |
| Phase 6 browser smoke | `npm run test:smoke` | `acceptance` / Portable browser and visual acceptance | Browser | Yes | Chromium | Gameplay integration |
| Phase 7 browser smoke | `npm run test:smoke:phase7` | `acceptance` / Portable browser and visual acceptance | Browser | Yes | Chromium | Housing / land compatibility |
| Urban Fabric browser smoke | `npm run test:smoke:urban-fabric` | `acceptance` / Portable browser and visual acceptance | Browser | Yes | Chromium | Cadastre / Save V9 |
| Isometric interaction smoke | `npm run test:smoke:isometric` | `acceptance` / Portable browser and visual acceptance | Browser | Yes | Chromium | Presentation |
| Isometric visual smoke | `python tests/smoke/isometric_visual_smoke.py` | `acceptance` / Portable browser and visual acceptance | Visual | Yes | Chromium | Presentation |
| Portable smoke aggregate | `npm run test:smoke:portable` | `acceptance` / Portable browser and visual acceptance | Browser/visual | Yes | Chromium | Cross-domain |
| Full portable acceptance | `npm run verify:full` | CI is deliberately decomposed into the same constituent gates | Full | Yes for completion | Portable + Chromium | Repository-wide |
| C++ GoogleTest/C ABI/N-API Debug suite | `ctest --test-dir cpp/build-msvc -C Debug --output-on-failure` | `native-msvc` / MSVC Debug tests | Native | Yes for Stack 0 | Windows/MSVC | Native migration substrate |
| Save V9 TS↔C++ differential round trip | `node --experimental-strip-types tests/native-v9-roundtrip.mjs <civic_native.node>` | `native-msvc` / Save V9 cross-language round trip | Native/persistence | Yes for Stack 0 | Windows/MSVC + Node 22 | Save V9 parity |
| MSVC Release compilation | `cmake --build cpp/build-msvc --config Release --parallel` | `native-msvc` / MSVC Release build | Native/release | Yes for Stack 0 | Windows/MSVC | Native build |
| Clang ASan/UBSan suite | `ctest --test-dir cpp/build-clang --output-on-failure` after sanitizer configuration | `native-clang-sanitized` | Native/sanitizer | Yes for Stack 0 | Linux/Clang | Native correctness / UB |
| Windows desktop launch/package | `npm run desktop:dist` + `node scripts/desktop-smoke.mjs release/win-unpacked/CivicFoundry.exe` | `Desktop Windows x64` / package | Platform | Yes | Windows x64 | Desktop host |
| Desktop host smoke (development Electron) | `npm run test:desktop:smoke` | Local only | Platform | No | Electron | Desktop host |

## Native migration prerequisites

Stack 0 pins the vcpkg registry baseline in `cpp/vcpkg.json`. Configure the native project with CMake 3.30+ and the vcpkg toolchain. The production gameplay runtime remains TypeScript-authoritative; native tests validate the migration substrate and shadow parity only.

Example Debug configuration:

```bash
cmake -S cpp -B cpp/build \
  -DCMAKE_TOOLCHAIN_FILE="$VCPKG_ROOT/scripts/buildsystems/vcpkg.cmake" \
  -DCIVIC_BUILD_TESTS=ON \
  -DCIVIC_BUILD_NAPI=ON
cmake --build cpp/build --config Debug
ctest --test-dir cpp/build -C Debug --output-on-failure
```

## Test classes in the Node suite

The `tests/*.test.ts` collection contains multiple architectural classes even though they share the Node runner:

- unit tests;
- invariants and conservation tests;
- deterministic replay/continuation tests;
- persistence and migration tests;
- compatibility-oracle tests;
- cross-domain integration tests;
- architecture and repository-policy tests;
- asset-pipeline contract tests;
- performance contracts where a deterministic budget is part of acceptance.

### Layout of the Node suite

The Node suite is organised as one **home file per domain**, not one file per feature slice. Every former file is a named `describe` block inside its home file, so a failure still names the original area (`describe("save-v7", …)`), and fixtures are shared by the blocks of one home. Each file is a separate Node process, so file boundaries are also the unit of parallelism.

| Home file | Covers |
| --- | --- |
| `repository_policy` | architecture, asset, build-script, desktop GPU runtime, naming and repository policy |
| `presentation-contract` | view-model contracts and isometric projection, autotile, render order, assets |
| `world-terrain` | `WorldFoundation`: terrain, geography, hydrology, flooding, spatial index, cost, performance budgets |
| `kernel-simulation` | kernel scheduler, commands/events, snapshots, core city loop, seeded determinism hash |
| `audit-regressions` | audit hardening, conservation, compound rollback, trip-demand conservation, Stack 0 recovery |
| `save-v6`, `save-v9` | Save V3–V6 and V7–V11 envelopes, migrations, adversarial inputs, replay/continuation |
| `economy-lifecycle` | firms, production, freight, economy presentation, Phase 6 headless diagnostics |
| `development-integration` | developer market, feasibility, policy, housing, tenure/relocation, land market, redevelopment |
| `service-core-integration` | public services, dispatch, incidents, accessibility, Phase 4 headless diagnostics |
| `transit-integration` | transit network, routing, vehicles, passengers, mode choice, 5R operations |
| `transport2-routing` | transportation graph and Transport 2.0 network, lanes, turns, routing, compatibility |
| `traffic-simulation` | traffic simulation and the road-hierarchy / pathfinding-cache budgets |
| `urban-fabric-integration` | cadastre, parcels, buildings, zoning, lifecycle, redevelopment, fuzz |
| `urban-fabric-runtime-authority` | live runtime authority and mutation soak (long-running, kept apart for parallelism) |
| `cpp-migration-baseline` | frozen TypeScript migration oracle and the V7 kernel parity baseline |
| `native-engine-bridge` | native shadow adapter (CI runs this file by path) |

Conventions that keep it this way:

- Add tests to the home file of their domain; do not create a new `tests/*.test.ts` unless a new domain appears. The TypeScript-rewrite monotonicity guard also forbids new TypeScript paths.
- Put fixtures needed by more than one home in `tests/support/`. Helpers used by one home live in that file; byte-identical helpers shared by several blocks are declared once at file top level.
- Keep long-running simulations (thousands of ticks) spread across homes so no single file dominates wall-clock time. The slowest file is the floor for `npm test`.

Browser and visual tests remain separate because they validate compiled/runtime integration that Node-only tests cannot prove. Native migration tests remain separate because they require a C++ toolchain and compiled addon.

## Local prerequisites for Tier 2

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
