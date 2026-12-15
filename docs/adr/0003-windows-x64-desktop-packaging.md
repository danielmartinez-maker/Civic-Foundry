# ADR 0003: Windows x64 Desktop Packaging

- Status: Accepted
- Date: 2026-12-14

## Context

ADR 0002 made Electron the Windows desktop host but deferred installer packaging. Players could only run the game from a source checkout (`npm run desktop`), so there was no distributable Windows application.

## Decision

Civic Foundry ships as a 64-bit Windows application built with `electron-builder` (pinned exactly in `package.json`):

- targets: an NSIS installer (per-user, choosable install directory, desktop and Start-menu shortcuts) and a portable single-file executable, both `x64` only;
- contents: the Electron host (`desktop/`) and the self-contained static build (`dist/`) in an `asar` archive; no `node_modules` are packaged because runtime dependencies are already vendored into `dist/vendor` (ADR 0002);
- the hardened host settings from ADR 0002 are unchanged (sandbox, context isolation, no Node integration, navigation and new windows denied); packaged builds additionally drop the default menu, hold a single-instance lock and set the Windows AppUserModelID `com.civicfoundry.desktop`;
- the application icon is generated at build time from original vector art (`tools/render_app_icon.py`), keeping binaries out of the repository;
- `.github/workflows/desktop-windows.yml` builds both artifacts on `windows-latest`, launches the packaged `CivicFoundry.exe` in smoke mode (`CIVIC_FOUNDRY_SMOKE=1`), and uploads the executables;
- Electron is kept on the latest patched release of its pinned major line.

## Consequences

- `npm run desktop:dist` produces `release/Civic-Foundry-<version>-win-x64-setup.exe` and `...-win-x64-portable.exe`; `npm run desktop:dir` produces an unpacked `release/win-unpacked/` for quick checks.
- Building the installer on Linux requires Wine; the canonical build is the Windows workflow.
- Saves stay in the Electron profile's local storage under the user's application data, so they survive reinstalls and are shared between the installed and portable copies.
- Code signing, auto-update and a 32-bit/ARM64 build are not adopted. Unsigned executables trigger Windows SmartScreen until a signing certificate is configured (`CSC_LINK`/`CSC_KEY_PASSWORD` in the workflow).
- `electron-builder`'s build-time dependency tree currently carries a `tar` advisory that is not shipped in the application; revisit when `electron-builder` moves to `tar` 8.
