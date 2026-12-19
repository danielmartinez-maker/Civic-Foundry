"""BUG-05: exercise default WebGL analytics, parcel picking, and Canvas redraws."""
from __future__ import annotations

import io
import os

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

from isometric_pass_a_smoke import route_asset

FIXTURE = """
async () => {
  const { SimulationCore } = await import('/src/simulation/core/SimulationCore.js');
  const { TerrainGrid } = await import('/src/world/terrain/TerrainGrid.js');
  const width = 32, height = 20;
  const terrain = new TerrainGrid(width, height, Array.from({length: width * height},
    () => ({elevation: .5, water: false, buildable: true, biome: 'grass'})));
  const core = new SimulationCore({terrain, seed: 7070, startingFunds: 2_000_000});
  const app = window.__civicApp;
  core.clock.setSpeed(0);
  if (!core.buildRoad(Array.from({length: 18}, (_, i) => ({x: i + 5, y: 11})), 'local').ok ||
      !core.buildRoad(Array.from({length: 6}, (_, i) => ({x: 23 + i, y: 11})), 'arterial').ok)
    throw new Error('road fixture failed');
  if (core.paintZone([{x: 12, y: 10}, {x: 15, y: 10}, {x: 16, y: 10}], 'residential').painted !== 3)
    throw new Error('zoning fixture failed');
  if (!core.placeUtility('power', 10, 12).ok || !core.placeUtility('water', 12, 12).ok ||
      !core.placeServiceFacility('fire_station', 13, 12).ok)
    throw new Error('service fixture failed');
  const a = core.transit.placeStop('surface_stop', 8, 10, core.treasury);
  const b = core.transit.placeStop('surface_stop', 19, 10, core.treasury);
  const line = core.transit.createLine('bus', 'Crosstown');
  if (!a.ok || !b.ok || !core.transit.setLineStops(line, [a.id, b.id]).ok ||
      !core.transit.setEnabled(line, true))
    throw new Error('transit fixture failed');
  core.buildings.restore(core.lots.list().map(lot => ({
    id: 'building:' + lot.id, lotId: lot.id, x: lot.x, y: lot.y,
    zone: lot.zone, definitionId: 'residential_cottage',
    status: 'occupied', constructionStartedTick: 0, completionTick: 0
  })));
  core.population.restore(18);
  core.step(30);
  app.core = core;
  app.tools.setTool('inspect');
  app.focusMapCell(14, 10);
}
"""

FRAMES = "() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))"
SERIALIZE = """async () => {
  const {serializeCore} = await import('/src/save/save.js');
  return JSON.stringify(serializeCore(window.__civicApp.core));
}"""
PROBE_HOUSING = """
() => {
  const canvas = document.querySelector('[data-testid="land-housing-overlay-canvas"]');
  const ctx = canvas.getContext('2d');
  const counters = {clearRect: 0, fill: 0, fillText: 0};
  window.housingPaintCounts = counters;
  for (const name of Object.keys(counters)) {
    const original = ctx[name].bind(ctx);
    ctx[name] = (...args) => { counters[name]++; return original(...args); };
  }
}
"""


def same_pixels(first, second):
    return ImageChops.difference(first, second).getbbox() is None


def world_image(page):
    page.evaluate(FRAMES)
    image = Image.open(io.BytesIO(page.locator("#world").screenshot())).convert("RGB")
    # Exclude the DOM dock/legend which are positioned above the world canvas.
    return image.crop((190, 100, image.width - 150, image.height - 110))


def pick_parcel(page, x, y):
    expect_id, box, center, points = page.evaluate(
        """([x,y]) => {
          const a = window.__civicApp, c = a.core, r = a.renderer;
          const id = a.tools.parcelIdAt(c, x, y);
          const tile = r.canvas.getBoundingClientRect();
          const center = r.worldToCanvas(x, y, c);
          return [id, {left:tile.left, top:tile.top}, center,
            c.cadastre.parcelPolygon(id).map(p => r.parcelMetersToCanvas(p, c))];
        }""",
        [x, y],
    )
    page.mouse.click(box["left"] + center["x"], box["top"] + center["y"])
    page.wait_for_function(
        "id => window.__civicApp.renderer.currentUrbanFabricSelectedParcelId === id",
        arg=expect_id,
    )
    return center, points


def main():
    env = os.environ.get("CIVIC_FOUNDRY_CHROMIUM")
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=env, headless=True,
            args=["--no-sandbox", "--disable-dev-shm-usage", "--use-gl=angle",
                  "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
        )
        page = browser.new_page(viewport={"width": 1280, "height": 850}, reduced_motion="reduce")
        failures = []
        page.on("pageerror", lambda error: failures.append(str(error)))
        page.route("http://civic.test/**", route_asset)
        page.goto("http://civic.test/", wait_until="domcontentloaded")
        page.get_by_test_id("start-city").click()
        page.wait_for_function("!!window.__civicApp", timeout=90_000)
        page.evaluate("() => window.__civicApp.renderer.preloadAssets()")
        page.evaluate(FIXTURE)
        assert page.evaluate("window.__civicApp.renderer.application.renderer.gl != null")
        before = page.evaluate(SERIALIZE)

        for turn in range(4):
            page.evaluate("() => { const a=window.__civicApp; a.selected=null; a.focusMapCell(14, 10); }")
            baseline = world_image(page)
            for layer, first, second in (("traffic", "congestion", "speed"),
                                         ("service", "fire", "police"),
                                         ("transit", "routes", "ridership")):
                select = page.get_by_test_id(f"{layer}-overlay")
                select.select_option(first)
                first_image = world_image(page)
                select.select_option(second)
                second_image = world_image(page)
                select.select_option("none")
                assert not same_pixels(baseline, first_image), (turn, layer, "no spatial overlay")
                assert not same_pixels(first_image, second_image), (turn, layer, "same mode pixels")
                assert same_pixels(baseline, world_image(page)), (turn, layer, "did not clear")
            page.evaluate("() => document.activeElement.blur()")
            page.keyboard.press("e")
            print(f"turn {turn}: six semantic modes and clearing verified", flush=True)

        assert page.evaluate(SERIALIZE) == before
        page.get_by_test_id("urban-fabric-overlay").select_option("zoning-envelope")
        for turn in range(4):
            page.evaluate("() => window.__civicApp.focusMapCell(14, 10)")
            cell, points = pick_parcel(page, 12, 10)
            assert len(points) == 4
            for axis in ("x", "y"):
                assert abs(sum(p[axis] for p in points) / 4 - cell[axis]) < 1e-6
            left, parcel = pick_parcel(page, 15, 10)
            right = page.evaluate("""() => {
              const a=window.__civicApp;
              return a.renderer.worldToCanvas(16,10,a.core);
            }""")
            for axis in ("x", "y"):
                assert abs((min(p[axis] for p in parcel) + max(p[axis] for p in parcel)) / 2 -
                           (left[axis]+right[axis])/2) < 1e-6
            page.evaluate("""() => {
              const a=window.__civicApp, r=a.renderer, rect=r.canvas.getBoundingClientRect();
              r.zoomBy(1.05, rect.width/2, rect.height/2);
              document.activeElement.blur();
            }""")
            page.keyboard.press("e")

        housing = page.get_by_test_id("land-housing-overlay")
        page.evaluate(PROBE_HOUSING)
        housing.select_option("occupancy")
        page.evaluate(FRAMES)
        visible = page.evaluate("window.housingPaintCounts")
        assert visible["clearRect"] >= 1 and visible["fill"] > 0
        for _ in range(7):
            page.evaluate(FRAMES)
        assert page.evaluate("window.housingPaintCounts") == visible
        page.evaluate("window.__civicApp.renderer.pan(12000,12000)")
        page.evaluate(FRAMES)
        offscreen = page.evaluate("window.housingPaintCounts")
        assert offscreen["clearRect"] == visible["clearRect"] + 1
        assert offscreen["fill"] == visible["fill"] and offscreen["fillText"] == visible["fillText"]
        page.set_viewport_size({"width": 1024, "height": 650})
        page.evaluate("() => window.__civicApp.focusMapCell(14, 10)")
        page.evaluate(FRAMES)
        assert page.evaluate("window.housingPaintCounts.fill") > offscreen["fill"]
        housing.select_option("none")
        page.evaluate(FRAMES)
        assert page.evaluate("""() => {
          const canvas = document.querySelector('[data-testid="land-housing-overlay-canvas"]');
          const pixels = canvas.getContext('2d').getImageData(0,0,canvas.width,canvas.height).data;
          return !pixels.some(Boolean);
        }""")
        assert page.evaluate(SERIALIZE) == before
        # Keep the viewport fixed, then update the actual authoritative housing
        # sample. A new snapshot should invalidate the retained paint.
        housing.select_option("occupancy")
        page.evaluate(FRAMES)
        pre_update = page.evaluate("window.housingPaintCounts")
        page.evaluate("window.__civicApp.core.step(10)")
        page.evaluate(FRAMES)
        assert page.evaluate("window.housingPaintCounts.clearRect") > pre_update["clearRect"]
        assert not failures, failures
        print("Parcel selection and housing invalidation verified", flush=True)
        browser.close()


if __name__ == "__main__":
    main()
