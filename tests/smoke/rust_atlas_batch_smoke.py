"""Measure the submitted WebGL triangles and atlas switches on the actual game."""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
from statistics import median
from io import BytesIO
from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright
import rust_game
from rust_game import CARD_ORIGIN, Game, HAS_SHEETS, ORIGIN, serve

# The current vertex contract is 28 bytes with a float32 sheet ID at byte 16.
# The old renderer started a new draw whenever an ordered triangle changed its
# atlas. Plain triangles use NO_SHEET and can be part of the current draw.
MEASURE = """
(() => {
  const context = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (type, ...args) {
    if (FORCE_BATCH && this.id === 'world' && type === 'webgl2') {
      this.setAttribute('data-atlas-mode', 'batched');
    }
    return context.call(this, type, ...args);
  };
  const gl = WebGL2RenderingContext.prototype;
  const clear = gl.clear, bufferData = gl.bufferData, draw = gl.drawArrays;
  const bufferSubData = gl.bufferSubData;
  const shaderSource = gl.shaderSource;
  window.atlasShaderCount = 0;
  gl.shaderSource = function (shader, source) {
    if (this.canvas.id === 'world' && source.includes('#define MULTI_ATLAS')) window.atlasShaderCount++;
    return shaderSource.call(this, shader, source);
  };
  let frame = null;
  let buffer = new Uint8Array(), transferred = 0, replaced = false;
  let completed = [];
  gl.clear = function (...args) {
    if (this.canvas.id === 'world') {
      if (frame?.draws.length) completed.push(frame);
      frame = { draws: [], capacity: buffer.length / 28, transferred, replaced,
                singleAtlasDraws: 0, previous: -1 };
      transferred = 0;
      replaced = false;
    }
    return clear.apply(this, args);
  };
  gl.bufferData = function (...args) {
    const bytes = args[1];
    if (this.canvas.id === 'world' && ArrayBuffer.isView(bytes)) {
      buffer = new Uint8Array(bytes);
      transferred += bytes.byteLength;
      replaced = true;
    }
    return bufferData.apply(this, args);
  };
  gl.bufferSubData = function (...args) {
    if (this.canvas.id === 'world') {
      buffer.set(args[2], args[1]);
      transferred += args[2].byteLength;
    }
    return bufferSubData.apply(this, args);
  };
  gl.drawArrays = function (mode, first, count) {
    if (frame && this.canvas.id === 'world') {
      frame.draws.push([mode, first, count]);
      // Count only submitted triangles. A smaller view can reuse a larger buffer.
      const data = new DataView(buffer.buffer);
      for (let i = first; i < first + count; i += 3) {
        const atlas = data.getFloat32(28 * i + 16, true);
        if (atlas >= 0 && atlas !== frame.previous) {
          frame.singleAtlasDraws++;
          frame.previous = atlas;
        }
      }
    }
    return draw.call(this, mode, first, count);
  };
  window.readAtlasFrames = () => {
    if (frame?.draws.length) completed.push(frame);
    const result = completed;
    completed = [];
    frame = null;
    return result;
  };
})();
"""


def check(width: int, height: int, force: bool = True) -> None:
    with sync_playwright() as pw:
        browser = pw.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"),
            headless=True, args=["--no-sandbox", "--disable-dev-shm-usage", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
        )
        page = browser.new_page(viewport={"width": width, "height": height})
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("console", lambda msg: errors.append(msg.text) if msg.type == "error" else None)
        page.add_init_script(MEASURE.replace("FORCE_BATCH", str(force).lower()))
        page.route(ORIGIN + "/**", serve)
        page.goto(ORIGIN + "/")
        page.wait_for_function(HAS_SHEETS)
        page.locator('#city-menu [data-do="play-living"]').click()
        game = Game(page)
        game.call("setSpeed", 0)
        game.settle()
        game.call("lookAt", 56, 36)
        game.settle()
        world = page.get_by_test_id("world-canvas").bounding_box()
        assert world
        page.mouse.move(world["x"] + world["width"] / 2, world["y"] + world["height"] / 2)
        for _ in range(24):
            page.mouse.wheel(0, 120)
        game.settle()
        save = game.call("save")
        page.evaluate("readAtlasFrames()")
        for i in range(8):
            game.call("lookAt", 56 + i % 2, 36)
            game.settle()
        frames = page.evaluate("readAtlasFrames()")
        assert frames, "no frame was drawn"
        for frame in frames:
            at = 0
            for mode, first, count in frame["draws"]:
                assert mode == 4 and first == at and count % 3 == 0, frame
                at += count
            assert 0 < at <= frame["capacity"], frame
            if frame["replaced"]:
                assert at == frame["capacity"], frame
            frame["vertices"] = at
        sent = sum(f["transferred"] for f in frames)
        full = sum(f["vertices"] * 28 for f in frames)
        print(f"{width}x{height}: uploaded {sent} of {full} vertex bytes", flush=True)
        assert sent < full, "no vertex data reused across redraws"
        old = median(f["singleAtlasDraws"] for f in frames)
        new = median(len(f["draws"]) for f in frames)
        print(f"{width}x{height}: {old} single-atlas draws, {new} submitted", flush=True)
        assert old >= 20, "fixture needs varied atlases"
        if force:
            assert new <= old / 10, "expected at least 10x fewer draw submissions"
            assert page.evaluate("atlasShaderCount") == 2, "batched shader was not compiled"
        else:
            assert new == old, "software renderer should keep the faster original path"
            assert page.evaluate("atlasShaderCount") == 0, "software renderer compiled the wide shader"
        assert game.call("save") == save, "rendering edited the city"
        if force and width == 1024:
            # Simulate a dropped graphics context and check that the same GPU
            # program, textures and authoritative state return.
            canvas = page.get_by_test_id("world-canvas")
            page.mouse.move(0, 0)
            game.settle()
            before = Image.open(BytesIO(canvas.screenshot())).convert("RGB")
            page.evaluate("""async()=>{
              const canvas = document.querySelector('#world');
              const ext = canvas.getContext('webgl2').getExtension('WEBGL_lose_context');
              if (!ext) throw Error('context loss extension missing');
              await new Promise(done=>{canvas.addEventListener('webglcontextlost',done,{once:true});ext.loseContext()});
              await new Promise(done=>setTimeout(done,100));
              await new Promise(done=>{canvas.addEventListener('webglcontextrestored',done,{once:true});ext.restoreContext()});
            }""")
            game.settle()
            after = Image.open(BytesIO(canvas.screenshot())).convert("RGB")
            # UI toasts are not part of the map, and can expire at any time.
            area = (100, 100, 650, 370)
            assert not ImageChops.difference(before.crop(area), after.crop(area)).getbbox(), "context recovery changed the map"
            assert game.call("save") == save
            assert page.evaluate("atlasShaderCount") == 4
        assert not errors, errors
        browser.close()


# Timed separately from the correctness smoke. No draw calls are stubbed and vertex
# bytes are never copied by the probe. Time is CPU submission, not GPU completion.
PROFILE = """
(() => {
  const context = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (type, ...args) {
    if (this.id === 'world' && type === 'webgl2') this.dataset.atlasMode = 'batched';
    return context.call(this, type, ...args);
  };
  const gl = WebGL2RenderingContext.prototype;
  const viewport = gl.viewport, clear = gl.clear, draw = gl.drawArrays;
  const data = gl.bufferData, sub = gl.bufferSubData;
  const raf = window.requestAnimationFrame.bind(window);
  let current, active = false, advanced = false, rows = [];
  window.requestAnimationFrame = fn => raf(time => {
    current = null;
    const start = performance.now();
    fn(time);
    if (current?.draws)
      rows.push({...current, callbackMs: performance.now() - start});
    current = null;
  });
  gl.viewport = function (...args) {
    if (active && this.canvas.id === 'world')
      current = { start: performance.now(), prepMs: null, painterMs: 0, bytes: 0,
                  draws: 0, vertices: 0, ordered: true, advanced, size: args.slice(2) };
    return viewport.apply(this, args);
  };
  gl.clear = function (...args) {
    if (current && this.canvas.id === 'world' && current.prepMs === null)
      current.prepMs = performance.now() - current.start;
    return clear.apply(this, args);
  };
  gl.bufferData = function (...args) {
    if (current && this.canvas.id === 'world' && args[0] === this.ARRAY_BUFFER)
      current.bytes += ArrayBuffer.isView(args[1]) ? args[1].byteLength : 0;
    return data.apply(this, args);
  };
  gl.bufferSubData = function (...args) {
    if (current && this.canvas.id === 'world' && args[0] === this.ARRAY_BUFFER)
      current.bytes += args[2].byteLength;
    return sub.apply(this, args);
  };
  gl.drawArrays = function (mode, first, count) {
    const result = draw.call(this, mode, first, count);
    if (current && this.canvas.id === 'world') {
      current.painterMs = performance.now() - current.start;
      current.ordered &&= mode === this.TRIANGLES && first === current.vertices && count % 3 === 0;
      current.vertices += count;
      current.draws++;
    }
    return result;
  };
  window.rendererTrace = async ({kind, frames, warm, width, height}) => {
    const app = window.__civicApp, canvas = document.querySelector('#world');
    const center = [Math.floor(width / 2), Math.floor(height / 2)];
    const prior = [canvas.style.width, canvas.style.height];
    rows = [];
    try {
      for (let i = -warm; i < frames; i++) {
        rows.length = i < 0 ? 0 : i;
        const before = rows.length;
        active = true;
        advanced = kind === 'active' && i % 3 === 0;
        if (kind === 'pan') app.lookAt(center[0] + (Math.abs(i) % 3) - 1, center[1]);
        if (kind === 'active' && i % 6 === 0)
          app.lookAt(center[0] + (Math.abs(i / 6) % 3) - 1, center[1]);
        if (kind === 'churn') {
          const x = Math.round(width * (i % 2 === 0 ? 0.25 : 0.75));
          const y = Math.round(height * (i % 2 === 0 ? 0.25 : 0.75));
          app.lookAt(x, y);
        }
        if (kind === 'resize') {
          canvas.style.width = i % 2 === 0 ? '100%' : '75%';
          canvas.style.height = i % 2 === 0 ? '100%' : '75%';
        }
        app.step(advanced ? 1 : 0);
        for (let tries = 0; rows.length === before && tries < 5; tries++)
          await new Promise(raf);
        active = false;
        if (rows.length !== before + 1) throw Error('Expected exactly one actual map draw');
      }
      return rows;
    } finally {
      active = false;
      [canvas.style.width, canvas.style.height] = prior;
    }
  };
  window.recoverFlat = async ({width, height}) => {
    const canvas = document.querySelector('#world');
    const ext = canvas.getContext('webgl2').getExtension('WEBGL_lose_context');
    if (!ext) throw Error('cannot test graphics-context recovery');
    await new Promise(done => {
      canvas.addEventListener('webglcontextlost', done, {once: true});
      ext.loseContext();
    });
    await new Promise(done => setTimeout(done, 100));
    const start = performance.now();
    await new Promise(done => {
      canvas.addEventListener('webglcontextrestored', done, {once: true});
      ext.restoreContext();
    });
    const frames = await rendererTrace({kind: 'stable', frames: 1, warm: 0, width, height});
    return {ms: performance.now() - start, first: frames[0]};
  };
})();
"""


def rss_kib(session) -> int | None:
    """Sum the RSS of this Chromium instance's processes (includes shared pages)."""
    processes = session.send("SystemInfo.getProcessInfo")["processInfo"]
    total = 0
    if not Path("/proc/self/status").exists():
        return None
    for process in processes:
        status = Path(f"/proc/{process['id']}/status")
        try:
            total += next(
                int(line.split()[1]) for line in status.read_text().splitlines()
                if line.startswith("VmRSS:")
            )
        except (FileNotFoundError, StopIteration, PermissionError):
            continue
    return total or None


def percentile(values: list[float], p: float) -> float:
    return sorted(values)[math.ceil(len(values) * p) - 1]


def stats(rows: list[dict]) -> dict:
    assert rows and all(row["ordered"] and row["prepMs"] is not None for row in rows)
    measures = {}
    for key in ("prepMs", "painterMs", "callbackMs"):
        values = [row[key] for row in rows]
        measures[key] = {
            "median": median(values), "p95": percentile(values, 0.95),
            "min": min(values), "max": max(values),
        }
    measures.update(
        bytes=sum(row["bytes"] for row in rows),
        vertices=sum(row["vertices"] for row in rows),
        frames=len(rows),
    )
    return measures


def profile(build: Path, initial: str, cases: list[str], args) -> dict:
    rust_game.GAME = build.resolve()
    with sync_playwright() as pw:
        launch = ["--no-sandbox", "--disable-dev-shm-usage"]
        if not args.hardware:
            launch += ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"]
        browser = pw.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"),
            headless=True, args=launch,
        )
        session = browser.new_browser_cdp_session()
        page = browser.new_page(
            viewport={"width": 1600, "height": 1000}, reduced_motion="reduce",
        )
        page.set_default_timeout(120_000)
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("console", lambda msg: errors.append(msg.text) if msg.type == "error" else None)
        page.add_init_script(PROFILE)
        origin = ORIGIN if args.no_thread else CARD_ORIGIN
        page.route(origin + "/**", serve)
        page.goto(origin + "/")
        page.wait_for_function(HAS_SHEETS)
        game = Game(page)
        result = {"browser": browser.version, "cases": {}}
        result["renderer"] = page.evaluate("""() => {
          const gl = document.querySelector('#world').getContext('webgl2');
          const info = gl.getExtension('WEBGL_debug_renderer_info');
          return gl.getParameter(info?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER);
        }""")
        if args.hardware:
            assert not any(word in result["renderer"].lower() for word in (
                "swiftshader", "llvmpipe", "software", "basic render",
            )), result["renderer"]
        for kind in cases:
            game.call("load", initial)
            game.settle()
            state = game.state()
            result["thread"] = state["hasThread"]
            assert result["thread"] == (not args.no_thread), result["thread"]
            population = page.locator('[data-hud="population"]').first.inner_text()
            result["population"] = int("".join(c for c in population if c.isascii() and c.isdigit()))
            game.call("lookAt", state["width"] // 2, state["height"] // 2)
            game.settle()
            # Fixed city state, camera, reduced-motion preference and viewport
            # permit exact comparison independently of the measured draw loop.
            image = page.get_by_test_id("world-canvas").screenshot()
            pixels = hashlib.sha256(Image.open(BytesIO(image)).convert("RGBA").tobytes()).hexdigest()
            memory_before = rss_kib(session)
            recovery = None
            if kind == "recovery":
                recovery = page.evaluate("args => recoverFlat(args)", {
                    "width": state["width"], "height": state["height"],
                })
                assert recovery["first"]["ordered"] and recovery["first"]["bytes"] > 0, recovery
            rows = page.evaluate("args => rendererTrace(args)", {
                "kind": kind, "frames": args.frames, "warm": args.warm,
                "width": state["width"], "height": state["height"],
            })
            assert len(rows) == args.frames, (kind, len(rows), args.frames)
            if kind == "resize":
                assert len({tuple(row["size"]) for row in rows}) > 1, "canvas did not resize"
            summary = stats(rows)
            if kind == "active":
                summary["tick_frames"] = stats([row for row in rows if row["advanced"]])
            memory_after = rss_kib(session)
            # Compare real save bytes, including the post-trace city for the active test.
            save = hashlib.sha256(game.call("save").encode()).hexdigest()
            image = page.get_by_test_id("world-canvas").screenshot()
            final_pixels = hashlib.sha256(Image.open(BytesIO(image)).convert("RGBA").tobytes()).hexdigest()
            result["cases"][kind] = dict(
                stats=summary, raw=rows, pixels=pixels, final_pixels=final_pixels, save=save,
                tick=game.state()["tick"], rss_kib=[memory_before, memory_after], recovery=recovery,
            )
            print(build.name, kind, json.dumps(summary, separators=(",", ":")), flush=True)
        assert not errors, errors
        browser.close()
        return result


def benchmark(argv: list[str]) -> None:
    parser = argparse.ArgumentParser(description="Paired actual WebGL renderer measurements")
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--city", type=Path, action="append", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--frames", type=int, default=300)
    parser.add_argument("--warm", type=int, default=45)
    cases = ["stable", "pan", "active", "churn", "resize", "recovery"]
    parser.add_argument("--cases", nargs="+", default=cases, choices=cases)
    parser.add_argument("--hardware", action="store_true")
    parser.add_argument("--no-thread", action="store_true")
    parser.add_argument("--enforce", action="store_true", help="Fail on missing or below-target evidence")
    args = parser.parse_args(argv)
    assert args.runs > 0 and args.frames >= 3 and args.warm > 0
    reports = {
        "baseline": str(args.baseline), "candidate": str(args.candidate),
        "hardware_requested": args.hardware, "forced_atlas": "batched",
        "viewport": [1600, 1000], "warm": args.warm, "frames": args.frames,
        "pairs_requested": args.runs, "cities": {},
    }
    for file in args.city:
        document = json.loads(file.read_text())
        document["clock"]["speed"] = 0
        initial = json.dumps(document, separators=(",", ":"))
        city = {"fixture_sha256": hashlib.sha256(initial.encode()).hexdigest(), "pairs": []}
        reports["cities"][str(file)] = city
        for pair in range(args.runs):
            order = ["baseline", "candidate"] if pair % 2 == 0 else ["candidate", "baseline"]
            found = {
                variant: profile(getattr(args, variant), initial, args.cases, args)
                for variant in order
            }
            for key in ("browser", "thread", "renderer", "population"):
                assert found["baseline"][key] == found["candidate"][key], key
            for kind in args.cases:
                a, b = (found[it]["cases"][kind] for it in ("baseline", "candidate"))
                for key in ("pixels", "final_pixels", "save", "tick"):
                    assert a[key] == b[key], (file.name, pair, kind, key)
                assert [(r["vertices"], r["draws"], r["size"]) for r in a["raw"]] == [
                    (r["vertices"], r["draws"], r["size"]) for r in b["raw"]
                ], (file.name, pair, kind, "draw ranges or canvas dimensions differ")
            city["pairs"].append(found)
            args.output.write_text(json.dumps(reports, separators=(",", ":")))
    reports["gate"] = gate(reports)
    args.output.write_text(json.dumps(reports, separators=(",", ":")))
    print(f"RETAINED_UPLOAD_REPLAY_COMPLETE {args.output}", flush=True)
    print(json.dumps(reports["gate"], indent=2), flush=True)
    if args.enforce and not reports["gate"]["pass"]:
        raise SystemExit(1)


def gate(reports: dict) -> dict:
    """Apply performance limits; a shortened pilot can never clear the hold."""
    cases = {"stable", "pan", "active", "churn", "resize", "recovery"}
    reasons = []
    comparisons = {}
    populations = []
    if reports["frames"] < 300:
        reasons.append("Fewer than 300 measured frames per condition")
    for path, city in reports["cities"].items():
        pairs = city["pairs"]
        population = pairs[0]["baseline"]["population"]
        populations.append(population)
        if len(pairs) < 5:
            reasons.append(f"{path}: fewer than five paired runs")
        if set(pairs[0]["baseline"]["cases"]) != cases:
            reasons.append(f"{path}: workload coverage incomplete")
        values = {}
        comparisons[path] = values

        def bound(name: str, ratio: float, limit: float) -> None:
            values[name] = ratio
            if ratio > limit:
                reasons.append(f"{path}: {name}: {ratio:.3f} exceeds {limit:.3f}")

        def ratio(kind: str, metric: str, stat: str) -> float:
            return median(
                pair["candidate"]["cases"][kind]["stats"][metric][stat]
                / max(pair["baseline"]["cases"][kind]["stats"][metric][stat], 0.000_001)
                for pair in pairs
            )

        def bytes_ratio(kind: str, ticks: bool = False) -> float:
            def sent(variant: str) -> int:
                stats_list = [pair[variant]["cases"][kind]["stats"] for pair in pairs]
                return sum((item["tick_frames"] if ticks else item)["bytes"] for item in stats_list)
            return sent("candidate") / max(1, sent("baseline"))

        for kind in pairs[0]["baseline"]["cases"]:
            if kind in ("stable", "pan"):
                bound(f"{kind}_median_prep_ratio", ratio(kind, "prepMs", "median"), 1 / 1.5)
                bound(f"{kind}_upload_bytes_ratio", bytes_ratio(kind), 0.30)
            elif kind == "active":
                bound("active_median_painter_ratio", ratio(kind, "painterMs", "median"), 0.80)
                bound("active_p95_painter_ratio", ratio(kind, "painterMs", "p95"), 0.90)
                bound("active_upload_bytes_ratio", bytes_ratio(kind), 0.70)
                bound("actual_tick_upload_bytes_ratio", bytes_ratio(kind, ticks=True), 0.70)
            else:
                bound(f"{kind}_median_painter_ratio", ratio(kind, "painterMs", "median"), 1.05)
                bound(f"{kind}_p95_painter_ratio", ratio(kind, "painterMs", "p95"), 1.05)
                if kind == "recovery":
                    for quantile, fn in (("median", median), ("p95", lambda a: percentile(a, 0.95))):
                        timings = {
                            variant: [
                                pair[variant]["cases"][kind]["recovery"]["ms"] for pair in pairs
                            ] for variant in ("baseline", "candidate")
                        }
                        bound(f"context_restore_{quantile}_ratio",
                              fn(timings["candidate"]) / fn(timings["baseline"]), 1.05)
            memory = [
                [pair[variant]["cases"][kind]["rss_kib"][-1] for pair in pairs]
                for variant in ("baseline", "candidate")
            ]
            if all(value is not None for variant in memory for value in variant):
                bound(f"{kind}_rss_ratio", median(memory[1]) / median(memory[0]), 1.10)
            else:
                reasons.append(f"{path}: {kind} RSS not measured")
    if not any(9_000 <= population <= 11_000 for population in populations):
        reasons.append("Missing a real ~10k city")
    if not any(36_000 <= population <= 44_000 for population in populations):
        reasons.append("Missing a real ~40k city")
    return {"pass": not reasons, "reasons": reasons, "candidate_over_baseline": comparisons}


if __name__ == "__main__":
    import sys

    if sys.argv[1:2] == ["bench"]:
        benchmark(sys.argv[2:])
    else:
        check(1600, 1000)
        check(1024, 650)
        check(1024, 650, force=False)
        print("RUST_ATLAS_BATCH_SMOKE_PASS")
