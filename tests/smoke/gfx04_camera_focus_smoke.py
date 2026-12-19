"""Check map focus with deterministic time against the real retained GPU renderer."""
from __future__ import annotations

import math
import os
from datetime import datetime, timezone

from playwright.sync_api import sync_playwright

from isometric_pass_a_smoke import DIST, route_asset

ORIGIN = "http://civic.test"
STARTER_CENTER = [60, 36]
CACHE_COUNTS = ("terrainRebuilds", "staticRebuilds", "objectRebuilds", "zoningRebuilds")
CAMERA_PROBE = """([x, y]) => {
  const { renderer, core } = window.__civicApp;
  const rect = document.querySelector('#world').getBoundingClientRect();
  const point = renderer.worldToCanvas(x, y, core);
  return {
    offset: [point.x - rect.width / 2, point.y - rect.height / 2],
    picked: renderer.canvasToCell(rect.left + rect.width / 2, rect.top + rect.height / 2, core),
    zoom: renderer.zoom,
    turn: renderer.quarterTurns,
    stats: renderer.debugSceneStats(),
  };
}"""
SAVE_PROBE = f"""async () => {{
  const {{serializeCore}} = await import('{ORIGIN}/src/save/save.js');
  return JSON.stringify(serializeCore(window.__civicApp.core));
}}"""


def probe(page, target):
    return page.evaluate(CAMERA_PROBE, target)


def distance(value):
    return math.hypot(*value["offset"])


def assert_centered(value, target):
    assert distance(value) < 0.5, value
    assert value["picked"] == {"x": target[0], "y": target[1]}, value


def assert_retained(before, after):
    assert {k: after["stats"][k] for k in CACHE_COUNTS} == {
        k: before["stats"][k] for k in CACHE_COUNTS
    }, (before, after)


def main():
    html = (DIST / "index.html").read_text().replace(
        "<head>", f'<head><base href="{ORIGIN}/">', 1
    )
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"),
            headless=True,
            args=["--no-sandbox", "--disable-dev-shm-usage", "--use-gl=angle",
                  "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.emulate_media(reduced_motion="no-preference")
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.clock.install(time=datetime.now(timezone.utc))
            page.route(f"{ORIGIN}/**", route_asset)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("Boolean(window.__civicApp)")
            page.evaluate("""async () => {
              const app = window.__civicApp;
              app.core.clock.setSpeed(0);
              await app.renderer.preloadAssets();
            }""")
            pause_at = datetime.fromtimestamp(page.evaluate("Date.now() + 200") / 1000, timezone.utc)
            page.clock.pause_at(pause_at)
            page.clock.run_for(48)

            gateways = page.evaluate("""() => {
              const core = window.__civicApp.core;
              return core.economyDomain.trade.listGateways()
                .filter(({x,y}) => core.roads.has(x,y)).map(({x,y}) => [x,y]);
            }""")
            assert len(gateways) >= 2, gateways
            first, second = gateways[:2]
            connection = "() => document.querySelector('[data-testid=outside-road]').click()"
            assert_centered(probe(page, STARTER_CENTER), STARTER_CENTER)
            original_save = page.evaluate(SAVE_PROBE)

            start = probe(page, first)
            page.evaluate(connection)
            assert probe(page, first)["offset"] == start["offset"], "focus jumped on click"
            page.clock.run_for(112)
            mid = probe(page, first)
            assert 1 < distance(mid) < distance(start), (start, mid)
            page.set_viewport_size({"width": width - 64, "height": height - 48})
            page.clock.run_for(240)
            finish = probe(page, first)
            assert_centered(finish, first)
            assert_retained(start, finish)
            assert finish["zoom"] == start["zoom"] and finish["turn"] == start["turn"]
            page.clock.run_for(64)
            assert probe(page, first)["stats"]["renderedFrames"] == finish["stats"]["renderedFrames"]

            page.evaluate(connection)
            page.clock.run_for(96)
            pre_arrow = probe(page, second)
            assert distance(pre_arrow) > 1
            page.keyboard.press("ArrowLeft")
            cancelled = probe(page, second)
            assert abs(cancelled["offset"][0] - pre_arrow["offset"][0] - 28) < 0.5
            page.clock.run_for(400)
            assert probe(page, second)["offset"] == cancelled["offset"]

            pre_home = probe(page, STARTER_CENTER)
            page.keyboard.press("Home")
            page.clock.run_for(96)
            assert 1 < distance(probe(page, STARTER_CENTER)) < distance(pre_home)
            page.keyboard.press("Escape")
            stop_home = probe(page, STARTER_CENTER)
            page.clock.run_for(400)
            assert probe(page, STARTER_CENTER)["offset"] == stop_home["offset"]

            page.emulate_media(reduced_motion="reduce")
            page.keyboard.press("Home")
            assert_centered(probe(page, STARTER_CENTER), STARTER_CENTER)
            page.clock.run_for(32)
            still = probe(page, STARTER_CENTER)
            page.clock.run_for(400)
            assert probe(page, STARTER_CENTER)["stats"]["renderedFrames"] == still["stats"]["renderedFrames"]
            assert_retained(start, still)
            assert page.evaluate(SAVE_PROBE) == original_save, "camera controls changed saved simulation"
            assert not errors, errors
            retained = {key: finish["stats"][key] for key in CACHE_COUNTS}
            moving_frames = finish["stats"]["renderedFrames"] - start["stats"]["renderedFrames"]
            print("GFX04_CAMERA_FOCUS_SMOKE_PASS", width, height, moving_frames, retained)
            page.close()
        browser.close()


if __name__ == "__main__":
    main()
