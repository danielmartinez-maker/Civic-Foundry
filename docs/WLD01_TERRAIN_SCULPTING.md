# WLD-01 terrain sculpting - PIN 52993

WorldFoundation owns physical heights, drainage and edit revisions. The terrain inspector offers raise/lower steps from 0.001 to 10 m and square brush radii from zero to three tiles; brushes clip at map edges. Level uses the selected tile's exact elevation. Each affected cell may change at most 10 m per command, within elevations -1000 to 8000 m.

Quotes report cut and fill in m^3 and include $100 mobilization, $2/m^3 cut and $4/m^3 fill, with existing per-cell preparation factors and cent rounding. Material is hauled away or imported; there is no second inventory. A flat 30 m tile raised by 1 m requires 900 m^3 fill and costs $3,700. Lowering costs $1,900. Quote revision and price must still match at commit; failed, stale, no-op and unaffordable commands spend nothing.

Permanent water and cuts through soil, bedrock or groundwater are rejected. Absolute bedrock/groundwater levels stay fixed as surface-relative depths change. Vegetation, contamination and soil class remain unchanged. Cardinal slopes/aspects and global depression/drainage routing rebuild deterministically. Existing flood results remain historical until a new explicit design storm; no previous damage is replayed.

Infrastructure anchors and legal parcel/building bounds protect both edited cells and grade neighbors. Bounds are conservative, including concave polygon gaps. Cadastre is never rebuilt by terrain edits. TerrainField, HydrologyModel and TerrainGrid preserve object identity for existing systems. Immutable backing-array checkpoints avoid copying the world on ordinary ticks; command or kernel failures restore world, projection, funds and revision. Water-intake caches follow hydrology state identity across commits and rollback. GPU terrain caches include edit revision.

Save V31 persists revision and original buildability permissions. Older saves migrate conservatively from stored booleans. A slope restriction can recover after grading when permission existed; authored exclusions cannot. Current-version malformed permissions/revisions fail candidate hydration without replacing a live city.

The inspector preserves raw drafts, updates quotes in place, rejects blanks, supports keyboard submission and restores focus. A paused city refreshes terrain once per edit. Regional map generation, the existing 120x72 starter and deterministic storm routing remain the accepted foundations of this packet.

## Verification

Focused public behavior, rollback, drainage, water-balance and migration tests are in the existing world/save/presentation test files. Browser coverage is `tests/smoke/wld01_terrain_smoke.py`. Final gate, browser and performance counts are recorded in the implementation PR and canonical claim history after integration.

Measured on this Windows checkout under verification load: 120x72 generated map, radius-three brush (49 edited cells), 234.80 ms for the committed edit. Ten thousand terrain checkpoints took 11.33 ms and retained the immutable drainage backing identity; exact regional V31 round trip and ten-tick continuation matched. These measurements describe this run, not a portable timing guarantee. Browser coverage passed both flat-fixture viewports and a generated 120x72 region. Independent review found the maximum-step quantization edge; its failing regression now passes after inward rounding without relaxing the 10 m cap.

Final local gate on integrated source `e2417856`: `npm run verify:fast` passed, 1533 tests passed, zero failed and five configured skips. The process tree used two CPUs (Node test files ran sequentially); no source test or timing threshold changed. The initial default-concurrency run had 1521 passed, one failure and five skips: the unchanged 480-unit fleet timing test took 2259 ms against 1000 ms. Its isolated rerun passed, and the complete affinity-limited gate passed the same test in 64 ms. Source validation checked eight atlas contracts; the production build passed. The portable browser suite passed on the preceding terrain implementation, and the refreshed integrated build passed all three terrain cases and both stop-journey viewport cases. Green-corridor compatibility passed both viewports. Implementation PR: #516; integration evidence follows after merge.

## Main integration

Implementation [#516](https://github.com/danielmartinez-maker/Civic-Foundry/pull/516) merged at `e8e9dd2239c9ebccdff2610568c6ba340855315a` on 2026-12-18. Eleven implementation blobs matched the reviewed head on main, and all 18 WLD-01 owner/core/save/presentation regressions passed after merge. Exact implementation head `8f6d77d1ab03d4db77d0f0311c1314d91f4d024b` passed acceptance, native MSVC, native Clang/sanitizers and Windows packaging/launch checks: [acceptance/native](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50341557855), [Windows package](https://github.com/danielmartinez-maker/Civic-Foundry/actions/runs/50341557864). Save V31 allocation is landed.
