# Isometric camera replay

Build the exact candidate and baseline in separate clean checkouts. In each, run:

```sh
npm ci
npm run build
python -m pip install playwright==1.55.0
python -m playwright install chromium
python tests/perf/camera_replay.py --output camera-replay.json
```

This measures browser frame callback intervals during the same paused 112×80
seeded city and camera path, with the traffic volume overlay off and on.
A fresh browser context per case avoids cross-case settings and cache state;
run order alternates, and one brief untimed camera loop warms the renderer.
Compare medians and nearest-rank p95 across the three individual runs.
Use the same browser, viewport and hardware for both sides. The reported Git
HEAD identifies the source checkout, so rebuild after switching commits or
changing any code.

The default forces Chromium's SwiftShader software adapter. Use
`--graphics system --headed` on a GPU-enabled host, and check the reported
adapter before claiming a hardware measurement. A browser frame interval is not
GPU execution time, and no browser result establishes native Electron
performance. The fixture does not model active simulation load or cold start.
