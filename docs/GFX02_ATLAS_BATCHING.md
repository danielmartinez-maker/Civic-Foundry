# GFX-02: order-preserving WebGL atlas batches

Claim 53462, accepted in #827. This is a presentation-only change to the flat Rust/WebAssembly renderer, not the separate 3D WebGPU view. It changes neither city state, save format, simulation, art, nor asset resolution.

## Bottleneck and design

The previous renderer uploaded one contiguous triangle buffer but gave every consecutive run of a single texture its own `drawArrays` call. Mixed roads, buildings, cars, plants and their shadows interleave many different atlas IDs because back-to-front alpha blending must preserve draw order. Sorting by sheet would be visually wrong.

The new path greedily groups consecutive complete triangles into spans with up to eight original atlas/dye pairs, staying within the 16 fragment texture units guaranteed by WebGL 2. It uses the unchanged vertex buffer and atlas textures, including the existing mipmaps. No texture copies, larger atlas, or new VRAM allocation are required (other than a second small shader program on supported cards). Explicit texture gradients are computed before the per-primitive sampler selection. Plain triangles and glows retain their existing semantics. The legacy path now iterates one corner per triangle instead of all three.

Reducing submissions does not necessarily reduce full frame time. On this cloud's emulated graphics device, wider shaders were slower in the full frame, despite the CPU submission savings. Auto mode therefore retains the smaller shader for identified software renderers and unknown/unsupported shader failures. Real or unclassified graphics devices compare submissions of the same moderately sized, atlas-heavy frame once, including GPU completion, and keep the wider shader only if two pairs in reverse order both show a measured margin: at least 15% and 0.2 ms. The check is bounded by scene size, a minimum 300 atlas runs, a fourfold submission reduction and an 80 ms legacy completion guard; it does not block ordinary frames once decided. Restoring a lost context rebuilds the shader and textures and resets the choice. This one-time calibration can cause a short hitch at first eligible frame. Its result does not certify every future workload.

For reproducible profiling only, the world canvas accepts `data-atlas-mode="legacy"` or `data-atlas-mode="batched"` before its initial context is created. The shipped page leaves it unset. Forcing the wider shader on an emulated card is not recommended.

## Measurements (cloud software graphics, not RTX 4050 FPS)

Baseline commit `0084a8909` and accepted claim `eb38aa8` differ only in the roadmap. A disposable 5,000-resident, 120×72 city from the earlier playtest was loaded at tick 250 and paused. Chromium software rendering, zoom 0.45, repeated camera changes between (60,36) and (61,36), identical vertex counts. CPU submission elapsed measured from WebGL clear to final draw command; it excludes simulation, mesh construction, and GPU completion.

| Viewport | Old draws | Forced eight-atlas draws | Old buffer vertices | Candidate buffer vertices | Old texture binds | Candidate binds |
|---|---:|---:|---:|---:|---:|---:|
| 1600×1000 | 741 | 9 | 60,726 | 60,726 | 1,482 | 142 |
| 1024×650 | 515 | 6 | 40,062 | 40,062 | 1,030 | 94 |

These are about 82× and 86× fewer draw submissions, **not** 82×/86× FPS. The first cloud probe recorded medians 1.4/0.7 ms old CPU submission, compared with 0.5/0.4 ms forced multi-atlas. A second old run measured 2.4/1.1 ms, showing timing variance. Software frame pacing also regressed in forced multi mode (183/83 ms old median versus 317/200 ms), which is why automatic selection does not blindly use it. The four-atlas experiment and wider-shader early-out experiment did not resolve that regression and were discarded. Hardware-specific full FPS and VRAM have not yet been measured on the user's laptop. Existing textures remain shared across both programs.

## Verification

- The actual prechange browser failed the regression at 1600×1000: 218 old atlas runs and 218 actual submissions, against a 10× submission-reduction target.
- `cargo test --locked -p prism-web --lib`: native batching, boundary/ordering, legacy exact grouping, calibration and software-detection tests.
- `python tests/smoke/rust_atlas_batch_smoke.py`: forced batching on a real built-in living city, exact consecutive triangle coverage and unchanged authoritative save; both 1600×1000 and 1024×650. The forced test only measures submission count, not FPS.
- Production-browser screenshots on the 5,000-resident fixture compared in uncontaminated map areas (UI notifications excluded): the widest per-channel difference in the first eight-atlas attempt was one 8-bit level due to explicit-gradient rounding. No visible change in sprite geometry or order.
- Final production adaptive build on the same software renderer stayed on the original shader: 741/515 draws, 60,726/40,062 vertices, 1.3/0.8 ms submission, and median continuous camera frame intervals 150/33 ms (versus 183/83 ms in the second old run). These noisy cloud timings are not evidence of a hardware FPS multiplier; they do confirm that the wider shader's measured software slowdown is avoided. The explicit forced eight-atlas regression submitted 7 draws instead of 226 on both viewports in the built-in living fixture. Automatic software mode submitted the original 226; context loss and recovery reproduced the map crop and save exactly. Seven native tests passed.
- Final forced build also passed a separate 5,000-resident context-loss test. Nine fixed-camera day/night/traffic-layer map crops (1,150×650 each; same positions and save) were compared against the original build. Every per-channel difference was ≤1/255, and mean absolute differences were ≤0.000155 channel levels. The recovered map crop was pixel-identical, with the same saved city.
