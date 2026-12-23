# ADR 0004: Players Run the Game in Rust

- Status: Accepted. [ADR 0005](0005-retire-typescript.md) has since removed the TypeScript game.
- Date: 2026-12-23
- Supersedes: the PixiJS renderer of ADR 0002. Its Electron host and WebGL stay.

## Context

The goal is to have the whole game in Rust. The simulation, panels, map and page are now ported. `npm run prism:test` compares the simulation, the texts and the shapes on the map with the TypeScript game tick by tick, and [Prism in Rust](../PRISM_RUST.md) records what was compared.

## Decision

- `npm run build` builds `engine/prism` as WebAssembly. The browser page and the Windows app both run it.
- The TypeScript game under `src/` stays as the reference. `npm run build:typescript` builds it, and players do not get it.
- A gameplay change goes into both, and the comparison in CI must pass. This ends when TypeScript is removed, which needs its own decision.
- Rust draws with WebGL 2 directly. PixiJS and Clipper2 stay only for the reference.
- The save format does not change. Each game opens the saves of the other, and the page keeps cities under the same names in the browser.

## Consequences

- Building the game needs Rust as well as Node. `engine/prism/rust-toolchain.toml` names the version.
- To go back, make `npm run build` call `scripts/build.mjs --typescript` and restore the browser smokes that it had. Saves need no change.
- Until TypeScript is removed, every gameplay change costs the work twice.
- Rust refuses some damaged saves that TypeScript opened. [Prism in Rust](../PRISM_RUST.md) lists them.
- The page needs WebGL 2, and says so where there is none.
