# GFX-02 · Reusing the flat map's vertex buffer

Each time the flat map draws, the page assembles its triangles in depth order. Many belong to the same ground, roads and buildings as in the last frame. The renderer used to send every vertex to WebGL again, including when only the light or camera uniforms changed.

`Card` in `engine/prism/web/src/gl.rs` now keeps the bytes it sent to its array buffer. It compares the current frame in 4 KiB blocks from each end and sends at most one contiguous update. This keeps WebGL call counts bounded when distant parts of the map change together. Identical vertices need no transfer. A frame that needs a larger buffer replaces it entirely. Shorter frames can reuse its beginning because draw ranges always come from the current mesh. Restoring a lost context creates a new card with an empty copy.

For frames of at least 32 KiB, a dirty span covering at least 75% of the current frame uses the original full-buffer upload instead. The CPU copy is discarded and the next seven changing frames use full uploads without scanning the vertex array. Four sampled words can end that pause early, but the first frame after resuming is always copied and uploaded in full. The sample never authorizes reuse: only the exact comparison does. The persistent cache has a 64 MiB cap that counts the vertex mirror and backing capacity for both atlas range lists. Frames outside the remaining budget use full uploads. A draw can build a temporary list, but drops the cache before the next frame if it crosses the limit.

The card also keeps the draw ranges for the current atlas mode. Only ranges completely inside the matching prefix survive. The renderer resumes at the end of the last complete range and lets new triangles extend it. A range that straddles an edit may use a texture first seen after the edit, so it must be rebuilt. A shorter frame trims the ranges even when it needs no upload.

The tradeoff is one extra byte vector sized for the largest mesh seen by the card, retained draw lists and comparison time. Measuring transfer volume alone cannot establish a frame rate improvement. Large changes may benefit less, especially on drivers that stall when updating part of an active buffer. The existing atlas selection, triangle order, camera, simulation and saves are unchanged.

## Evidence for PIN 58577

- In the native `pace grow 10000` fixture at 1920 × 1080, a median of 60% of leading vertices matched the previous picture on frames following a tick, excluding the first picture. After 600 warm-up ticks, the figure was 55%. This measures the opportunity before considering block alignment or buffer growth.
- In a separate Chromium WebGL2 check, the Rust upload decision function was compiled to WebAssembly. A synthetic sequence of 120 frames alternated between 20,500 and 26,000 triangles, with small edits and occasional changes at both ends. Reading the active buffer back matched all 120 inputs. One full upload, 95 partial updates and 24 redraws without transfers sent 11,542,048 bytes instead of 248,220,000. This is a localized-edit test, not a gameplay speed measurement.
- In a Chromium SwiftShader microbenchmark with a 2,184,000-byte frame, checking for changes and submitting the WebGL update took 0.21–0.24 ms for identical frames and 0.23–0.25 ms for one interior change. A full upload took 0.43–0.50 ms. Changing both ends took 0.68–0.69 ms because the renderer had to copy the changes and send nearly the entire frame. These are the medians of 11 groups of 24 calls in two runs, excluding drawing and GPU completion. The initial byte comparison took 1.27 ms for identical frames. The shipped comparison checks four 64-bit words at a time.
- Run `cargo test --locked -p prism-web --lib gl::tests` in `engine/prism` for the buffer and batching tests. After building, run `python tests/smoke/rust_atlas_batch_smoke.py` from the repository root. The browser check accounts for full and partial uploads, checks draw order and atlas selection, and compares the map after context restoration.

## Renderer acceptance hold

The synthetic measurements above were made before the adaptive full-upload change and are not the release gate. Use exact current-main and candidate production browser builds (or their matching Windows package contents), the same Chromium, machine, atlas mode and generated cities. For example, run the existing `pace` example from current main for each size:

```sh
mkdir -p /tmp/retained-upload-cities
cd engine/prism
cargo run --release --locked -p prism-game --example pace -- grow 10000 /tmp/retained-upload-cities
cargo run --release --locked -p prism-game --example pace -- grow 40000 /tmp/retained-upload-cities
cd ../..
python tests/smoke/rust_atlas_batch_smoke.py bench \
  --baseline /path/to/main/dist --candidate /path/to/candidate/dist \
  --city /tmp/retained-upload-cities/city-10000.json \
  --city /tmp/retained-upload-cities/city-40000.json \
  --output /tmp/retained-upload-pairs.json --enforce
```

This is separate from ordinary correctness smoke. It records five alternating paired runs and 300 drawn frames per condition after warmup, actual uploaded bytes, the actual resident count, and raw timings. A deterministic active trace advances the real city every third draw and pans every sixth; tick frames are also reported separately so repeated frames do not hide costly updates. The other traces force unchanged draws, pan locally, jump between distant places, resize, and restore a deliberately lost graphics context. The browser runs the real draw calls throughout. Paired fixed-camera and final RGBA screenshots, save bytes, draw counts and submitted vertex counts must match. The ordinary smoke independently checks the extent and order of every submitted range and checks context-restored pixels.

The measuring hook times CPU submission from the map's WebGL viewport call through its final draw. It separately reports upload and range preparation through the first clear, and the full animation callback (including mesh assembly and other game work). It does not time GPU completion or establish hardware FPS. Default runs use Chromium SwiftShader; `--hardware` rejects a software graphics renderer. Linux Chromium process RSS is sampled outside the timed loop and sums process readings including shared pages, so large differences need investigation rather than a precise heap attribution.

`--enforce` exits nonzero on missing samples, quality differences or failure to meet the posted limits: 1.5× median upload/range preparation and 70% less upload traffic on stable and pan cases; 20% lower median and 10% lower p95 flat-render CPU submission on active cases; 30% less upload traffic on active and tick-only samples; no more than 5% median or p95 slowdown during churn, resize or recovery. It also reports and holds more than 10% RSS growth. The final exact head still needs the full Rust replay, portable and Windows gates and review of the raw evidence. Pilot runs never clear the hold.
