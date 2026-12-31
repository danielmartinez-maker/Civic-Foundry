"""Measure the submitted WebGL triangles and atlas switches on the actual game."""
from __future__ import annotations

import os
from statistics import median
from io import BytesIO
from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright
from rust_game import Game, HAS_SHEETS, ORIGIN, serve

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


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
    check(1024, 650, force=False)
    print("RUST_ATLAS_BATCH_SMOKE_PASS")
