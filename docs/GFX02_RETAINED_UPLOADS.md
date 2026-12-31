# GFX-02 · Reusing the flat map's vertex buffer

Each time the flat map draws, the page assembles its triangles in depth order. Many belong to the same ground, roads and buildings as in the last frame. The renderer used to send every vertex to WebGL again, including when only the light or camera uniforms changed.

`Card` in `engine/prism/web/src/gl.rs` now keeps the bytes it sent to its array buffer. It compares the current frame in 4 KiB blocks from each end and sends at most one contiguous update. This keeps WebGL call counts bounded when distant parts of the map change together. Identical vertices need no transfer. A frame that needs a larger buffer replaces it entirely. Shorter frames can reuse its beginning because draw ranges always come from the current mesh. Restoring a lost context creates a new card with an empty copy.

The tradeoff is one extra byte vector sized for the largest mesh seen by the card, plus comparison time. Measuring transfer volume alone cannot establish a frame rate improvement. Large changes may benefit less, especially on drivers that stall when updating part of an active buffer. The existing atlas selection, triangle order, camera, simulation and saves are unchanged.

## Evidence for PIN 58577

- In the native `pace grow 10000` fixture at 1920 × 1080, a median of 60% of leading vertices matched the previous picture on frames following a tick, excluding the first picture. After 600 warm-up ticks, the figure was 55%. This measures the opportunity before considering block alignment or buffer growth.
- In a separate Chromium WebGL2 check, the Rust upload decision function was compiled to WebAssembly. A synthetic sequence of 120 frames alternated between 20,500 and 26,000 triangles, with small edits and occasional changes at both ends. Reading the active buffer back matched all 120 inputs. One full upload, 95 partial updates and 24 redraws without transfers sent 11,542,048 bytes instead of 248,220,000. This is a localized-edit test, not a gameplay speed measurement.
- Run `cargo test --locked -p prism-web --lib gl::tests` in `engine/prism` for the buffer and batching tests. After building, run `python tests/smoke/rust_atlas_batch_smoke.py` from the repository root. The browser check accounts for full and partial uploads, checks draw order and atlas selection, and compares the map after context restoration.
