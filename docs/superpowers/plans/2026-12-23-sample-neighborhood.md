# Sample Neighborhood Implementation Plan

**Goal:** Show one finished neighborhood in the new style, in the game.

**Spec:** `docs/superpowers/specs/2026-12-23-blender-sprite-art-design.md`

- [x] Sheets, scales, sides, lots and shadows in `engine/prism/game/src/scene/art.rs`
      and `PassAAssetManifest.ts`; `scripts/prism/parity.mjs` compares them.
- [x] Draw lots and shadows below everything that stands, in both maps.
- [x] Let `assets/rendered/` through the asset policy and copy it in the build.
- [x] Models, paint and packing in `engine/prism/art`.
- [x] Render all sheets and check them in the game from all four sides.
- [ ] The owner's verdict on the style.
- [ ] Draw only what changed, and measure it on the same city as before.
