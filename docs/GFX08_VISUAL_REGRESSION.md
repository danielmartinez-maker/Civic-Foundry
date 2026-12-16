# GFX-08 — Deterministic visual regression acceptance

Task: GFX-08 · Claim PIN: 82761 · Owner: ChatGPT-GPT-6

## Purpose and ownership

The existing isometric visual smoke already constructs a fixed-seed, paused 40 × 24 city, renders nine named scenes, checks atlas integrity and writes PNG evidence to `test-artifacts/isometric-pass-a/`. The missing acceptance contract was pixel-level stability after a sequence of viewport and analytical-overlay changes. The renderer is presentation-only; this slice does not change simulation, saves, UI commands, native authority or the runtime atlas sources.

## Executable contract

`python tests/smoke/isometric_visual_smoke.py` (already part of `npm run verify:full`) now:

1. Builds the existing fixed-seed scene and captures seven ordinary views plus a traffic-volume and a service-quality overlay view.
2. Requires the service-quality overlay to alter at least 0.01% of pixels (RGB differences above eight channel values) relative to the same viewport with the overlay off. This prevents a silently inert view from passing a mere screenshot-variance check.
3. Clears overlays and revisits each of the seven ordinary views after pan/retained-cache transitions. Re-enables the traffic and service overlays and revisits those two scenes. Compares each repeated PNG with the reference captured earlier in the same Chromium process.
4. Counts pixels whose **largest RGB channel difference exceeds 8**, records the changed fraction, mean absolute per-channel error and tight changed-pixel bounding box. A replay fails if the changed fraction exceeds 0.5% or mean channel error exceeds 0.35. Thresholds allow limited raster noise, not visible content changes.
5. Saves a ×5-magnified RGB difference image named `<scene>-diff.png` in the ignored test-artifact directory for every failed pixel comparison. Existing page-error, atlas, manifest, nine-scene, and screenshot-diversity assertions remain required.

The two comparison thresholds are independent: neither a large sparse change nor widespread subtle damage can hide behind the other. A size mismatch is an immediate error; no resizing or alignment silently excuses a regression. Identical frames produce zero changed pixels and no bounding box.

## Running and interpreting results

Install Node dependencies, Python Pillow and Playwright, and Playwright Chromium as instructed in `docs/TEST_MATRIX.md`. Run:

```bash
python tests/smoke/test_visual_regression.py
npm run verify:full
```

The focused eight-case Python unit suite covers identical frames, tolerable color noise, localized edits, image-size mismatch, invalid thresholds, actual changed overlays, pass thresholds and diagnostic output. The portable CI workflow already executes the isometric visual smoke, so the scene-replay gate is part of ordinary acceptance without any new dependency or CI workflow change.

**Scope of assurance:** in-process baseline/replay comparisons catch stale retained chunks, scene invalidation problems, overlay leakage and unstable camera/overlay rendering on the same Chromium runner. They do **not** guarantee that two different builds have identical art or that different GPU drivers rasterize identically. Cross-build pixel-golden approval requires runner-pinned reference captures and an explicit baseline-change review; do not claim that CI currently enforces an inter-release golden set.

## Constraints

- No new tracked TypeScript file, npm dependency, binary screenshot baseline or generated artifact.
- No game-state or save-format mutations from the comparison functions.
- Deterministic scenario uses the existing fixed seed and paused simulation clock.
- Keep thresholds and scene coordinates documented; do not weaken them merely to make a red build green.
- If screenshots legitimately change due to renderer work, inspect the saved difference and confirm visual intent before updating comparison criteria.
