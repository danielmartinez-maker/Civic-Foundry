# PRF-06: Provisional Desktop Hardware Tiers

> The scripts and tests named here belonged to the TypeScript game, which is [retired](adr/0005-retire-typescript.md). They are in commit `0926cf72`.

This slice adds **read-only, nonblocking** desktop compatibility advice. It does not make the gameplay faster, measure actual FPS, change simulation or save state, or certify any hardware for a target frame rate.

## Reference tiers

| Tier | Installed RAM | Logical CPU threads | Chromium WebGL2 status |
| --- | --- | --- | --- |
| Below baseline | Under 8 GiB, or under 4 threads, or WebGL2 disabled/software-only | Any one deficient metric is sufficient | Disabled/software-only means potential compatibility risk, not proof the game cannot launch |
| Baseline | At least 8 GiB | At least 4 | Hardware acceleration reported enabled |
| Recommended | At least 16 GiB | At least 8 | Hardware acceleration reported enabled |
| Unverified | Any metric absent or invalid, with no confirmed deficiency | Unknown is not a pass | Hardware acceleration unconfirmed |

The numbers are **provisional planning reference points**, not empirically certified minimum or recommended requirements. A logical CPU thread does not measure per-core throughput; installed memory does not measure spare RAM; Electron's WebGL2 status does not prove driver stability, available VRAM, scene throughput or shader performance. Hardware below the baseline may still launch; better hardware does not guarantee 60/120 FPS. Actual minimum/recommended specifications require repeatable benchmark fixtures and scene-level profiling before release.

## Behavior and authority

- `desktop/hardware-tiers.mjs` evaluates OS-reported memory and logical CPU count alongside Electron's read-only WebGL2 acceleration status. Invalid/missing readings produce **unverified**, never a false recommended result. Software/disabled WebGL2 or a deficient numeric reading produces **below-baseline**. All documented accelerated statuses are recognized; the reduced-performance `enabled_readback` path is capped at **baseline**, never recommended.
- `desktop/main.mjs` reads `node:os` after Electron is ready but defers `app.getGPUFeatureStatus()` until the first `gpu-info-update`, as required by Electron's API contract. Subsequent events refresh the advisory. This is host-side diagnostics, not a new game-state owner.
- The structured profile is printed as `CIVIC_FOUNDRY_HARDWARE_PROFILE {...}` in the Electron host log for reproducible support diagnostics. No device identifiers, serial numbers, installed application lists or external telemetry are collected.
- Only below-baseline or unverified profiles display a small nonmodal, accessible advisory. It uses text content instead of HTML injection, has a keyboard-accessible **Dismiss** control, and stays dismissed for that window. When an unknown GPU status later resolves to a qualifying profile, the advisory disappears. The game remains playable; no modal warning, forced exit, additional dependency, IPC bridge or persistent setting is introduced.

## Acceptance and verification

Focused contract: `node --experimental-strip-types --test tests/build_script.test.ts`. Boundary, insufficiency, disabled/software GPU, incomplete-data and plain-text notification cases are covered. Desktop source wiring and hardened BrowserWindow settings are also asserted.

Repository gate: `npm run verify:fast`, `npm run verify`. Windows desktop runtime: `npm run build && npm run test:desktop:smoke`. Packaged host smoke: `npm run desktop:dir` followed by `node scripts/desktop-smoke.mjs release/win-unpacked/CivicFoundry.exe`. The production installer configuration includes `desktop/**`, so the policy module is shipped with the Electron entrypoint.

There is no persisted-state addition, schema migration, simulation RNG change, new TypeScript file, native cutover or additional dependency. Follow-up performance certification belongs to PRF-01 benchmark evidence and future target-hardware testing, not this advisory slice.
