"""Replay the same paused city/camera path for renderer comparisons."""
from __future__ import annotations

import argparse
import json
import math
import mimetypes
import pathlib
import platform
import statistics
import subprocess
from urllib.parse import unquote, urlsplit

from playwright.sync_api import TimeoutError as PlaywrightTimeout
from playwright.sync_api import sync_playwright

ROOT = pathlib.Path(__file__).resolve().parents[2]
SEED = 5150
VIEWPORT = {"width": 1440, "height": 900}
SETUP = """async seed => {
  const { SimulationCore } = await import('/src/simulation/core/SimulationCore.js');
  const { TerrainGrid } = await import('/src/world/terrain/TerrainGrid.js');
  const app = window.__civicApp, width = 112, height = 80;
  const cells = Array.from({length:width * height}, (_, i) => ({
    elevation:.5,water:false,buildable:true,biome:i%37===0?'forest':'grass',
  }));
  app.core = new SimulationCore({terrain:new TerrainGrid(width,height,cells),
    seed, startingFunds:100000000});
  app.core.clock.setSpeed(0);
  const buildings = [];
  for (let y=6; y<74; y+=5) {
    app.core.buildRoad(Array.from({length:100},(_,i)=>({x:i+6,y})),'local');
    for (let x=7; x<106; x+=2) {
      const zone = (y%2===0) ? 'residential' : 'commercial';
      buildings.push({id:`bench:${x}:${y}`,lotId:`bench-lot:${x}:${y}`,
        x,y:y-1,zone,definitionId:zone==='residential'?'residential_cottage':'commercial_shop',
        status:'occupied',constructionStartedTick:0,completionTick:0});
    }
  }
  app.core.buildings.restore(buildings);
  await app.renderer.preloadAssets();
  const p=app.renderer.worldToCanvas(55,40,app.core);
  const c=document.querySelector('#world').getBoundingClientRect();
  app.renderer.pan(c.width/2-p.x,c.height/2-p.y);
  return {width,height,buildings:app.core.buildings.list().length};
}"""
REPLAY = """async ({frames, measureGpu}) => {
  const r = window.__civicApp.renderer;
  const next = () => new Promise(requestAnimationFrame);
  const canvas = document.querySelector('#world');
  const gl = measureGpu ? canvas?.getContext('webgl2') : null;
  const timer = gl?.getExtension('EXT_disjoint_timer_query_webgl2') ?? null;
  for(let i=0;i<8;i++) await next();
  let previous = await next();
  const intervals = [], cameraCpuMs = [], queries = [];
  for(let i=0;i<frames;i++){
    const angle = 2*Math.PI*i/frames;
    const query = timer ? gl.createQuery() : null;
    if(query) gl.beginQuery(timer.TIME_ELAPSED_EXT, query);
    const start = performance.now();
    r.pan(7*Math.cos(angle), 5*Math.sin(angle));
    cameraCpuMs.push(performance.now()-start);
    const timestamp = await next();
    if(query) {
      gl.endQuery(timer.TIME_ELAPSED_EXT);
      queries.push(query);
    }
    intervals.push(timestamp-previous);
    previous=timestamp;
  }
  // Never block the GPU to fetch query results; unavailable samples stay missing.
  for(let i=0;i<8;i++) await next();
  const disjoint = timer ? Boolean(gl.getParameter(timer.GPU_DISJOINT_EXT)) : false;
  const gpuMs = [];
  for(const query of queries) {
    if(!disjoint && gl.getQueryParameter(query, gl.QUERY_RESULT_AVAILABLE)) {
      const nanoseconds = gl.getQueryParameter(query, gl.QUERY_RESULT);
      if(Number.isFinite(nanoseconds) && nanoseconds>=0) gpuMs.push(nanoseconds/1e6);
    }
    gl.deleteQuery(query);
  }
  return {intervals, cameraCpuMs, gpuMs,
    gpuTimerAvailable:Boolean(timer), gpuTimerDisjoint:disjoint,
    gpuQueriesIssued:queries.length};
}"""


def serve_asset(route, dist):
    path = (dist / (unquote(urlsplit(route.request.url).path).lstrip("/") or "index.html")).resolve()
    if dist not in path.parents or not path.is_file():
        route.fulfill(status=404)
        return
    route.fulfill(path=path, content_type=mimetypes.guess_type(path.name)[0] or "application/octet-stream")


def summarize(samples):
    sorted_samples = sorted(samples)
    return {
        "median_ms": round(statistics.median(samples), 3),
        "p95_ms": round(sorted_samples[math.ceil(len(samples)*0.95)-1], 3),
        "min_ms": round(sorted_samples[0], 3),
        "max_ms": round(sorted_samples[-1], 3),
    }


def summarize_frames(result):
    intervals = result["intervals"]
    cpu = result["cameraCpuMs"]
    measured = {
        **summarize(intervals),
        "camera_cpu_ms": summarize(cpu),
        "slow_frames_over_50ms": sum(value > 50 for value in intervals),
        "slow_frame_fraction": round(sum(value > 50 for value in intervals) / len(intervals), 4),
        "gpu_timer_available": result["gpuTimerAvailable"],
        "gpu_timer_disjoint": result["gpuTimerDisjoint"],
        "gpu_samples_received": len(result["gpuMs"]),
        "gpu_queries_issued": result["gpuQueriesIssued"],
        "gpu_elapsed_ms": summarize(result["gpuMs"]) if result["gpuMs"] else None,
    }
    return measured


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--frames", type=int, default=120)
    parser.add_argument("--graphics", choices=["software", "system"], default="software")
    parser.add_argument("--headed", action="store_true")
    parser.add_argument("--executable", type=pathlib.Path, help="use an explicit Chromium binary")
    parser.add_argument("--output", type=pathlib.Path)
    opts = parser.parse_args()
    if opts.runs < 1 or opts.frames < 12:
        parser.error("require at least one run and 12 frames")
    dist = ROOT / "dist"
    if not (dist / "src/main.js").is_file():
        parser.error("dist build missing; run npm run build:typescript")
    source_head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    args = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] if opts.graphics == "software" else []
    with sync_playwright() as p:
        browser = p.chromium.launch(headless=not opts.headed, args=args, executable_path=opts.executable)
        cdp = browser.new_browser_cdp_session()
        gpu = cdp.send("SystemInfo.getInfo")["gpu"]
        report = {
            "source_head":source_head, "seed":SEED, "viewport":VIEWPORT,
            "renderer_mode_requested":opts.graphics, "headless":not opts.headed,
            "os":platform.platform(), "chromium":browser.version,
            "adapter":gpu.get("auxAttributes", {}).get("glRenderer"),
            "gpu_devices":gpu.get("devices"), "frames_per_run":opts.frames,
            "measurement":"rAF frame intervals and CPU camera work; optional EXT_disjoint_timer_query_webgl2 GPU command elapsed time when available (not end-to-end frame latency)",
            "cases":{"none":[], "volume":[]},
        }
        for run in range(opts.runs):
            for overlay in (("none", "volume") if run % 2 == 0 else ("volume", "none")):
                page = browser.new_page(viewport=VIEWPORT, device_scale_factor=1)
                page.route("**/*", lambda route: serve_asset(route, dist) if route.request.url.startswith("http://civic.test/") else route.abort())
                errors = []
                page.on("pageerror", lambda err: errors.append(str(err)))
                try:
                    page.goto("http://civic.test/")
                    try:
                        page.wait_for_function("() => !!window.__civicApp")
                    except PlaywrightTimeout as err:
                        raise RuntimeError(f"game startup timed out: {errors}") from err
                    fixture = page.evaluate(SETUP, SEED)
                    if report.setdefault("fixture", fixture) != fixture:
                        raise AssertionError("fixture differs between runs")
                    page.get_by_test_id("traffic-overlay").select_option(overlay)
                    page.evaluate(REPLAY, {"frames": min(24, opts.frames), "measureGpu": False})  # Warm caches outside timing.
                    samples = page.evaluate(REPLAY, {"frames": opts.frames, "measureGpu": True})
                    intervals = samples["intervals"]
                    cpu = samples["cameraCpuMs"]
                    if errors or len(intervals) != opts.frames or len(cpu) != opts.frames or any(t<=0 or not math.isfinite(t) for t in intervals):
                        raise RuntimeError(f"invalid camera replay: {errors}")
                    if any(t<0 or not math.isfinite(t) for t in cpu):
                        raise RuntimeError("invalid camera CPU samples")
                    report["cases"][overlay].append({"run":run+1, **summarize_frames(samples)})
                finally:
                    page.close()
        browser.close()
    result = json.dumps(report, ensure_ascii=False, indent=2) + "\n"
    if opts.output:
        opts.output.write_text(result, encoding="utf-8")
    else:
        print(result, end="")


if __name__ == "__main__":
    main()
