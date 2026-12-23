from __future__ import annotations

import mimetypes
import pathlib
from urllib.parse import urlparse

from playwright.sync_api import sync_playwright

ROOT = pathlib.Path(__file__).resolve().parents[2]
DIST = ROOT / "dist"
ATLAS_NAMES = (
    "terrain", "roads", "utilities", "vehicles", "ground", "streets", "homes", "shops", "flora", "cars", "lots", "shadows",
    "midrise", "workshops", "factories", "towers", "offices", "public", "sites", "yards", "shades",
)


def route_asset(route, request):
    parsed = urlparse(request.url)
    rel = parsed.path.lstrip("/") or "index.html"
    path = (DIST / rel).resolve()
    if DIST.resolve() not in path.parents and path != DIST.resolve():
        route.abort()
        return
    if not path.is_file():
        route.fulfill(status=404, body="not found")
        return
    content_type = mimetypes.guess_type(path.name)[0] or "application/octet-stream"
    route.fulfill(status=200, body=path.read_bytes(), headers={"Content-Type": content_type})


def page_point(page, x: int, y: int) -> tuple[float, float]:
    point = page.evaluate(
        "([x,y]) => window.__civicApp.renderer.worldToCanvas(x,y,window.__civicApp.core)",
        [x, y],
    )
    box = page.locator("#world").bounding_box()
    if not box:
        raise AssertionError("world canvas has no bounding box")
    return box["x"] + point["x"], box["y"] + point["y"]


def main() -> None:
    if not (DIST / "src/main.js").is_file():
        raise RuntimeError("dist build missing; run npm run build:typescript first")
    for name in ATLAS_NAMES:
        path = DIST / "assets" / "atlases" / f"{name}.png"
        if not path.is_file() or path.stat().st_size < 100:
            raise RuntimeError(f"missing or empty runtime atlas: {path}")

    html = (DIST / "index.html").read_text().replace("<head>", '<head><base href="http://civic.test/">', 1)
    errors: list[str] = []

    with sync_playwright() as p:
        browser = p.chromium.launch(headless=True, args=["--no-sandbox", "--disable-dev-shm-usage"])
        page = browser.new_page(viewport={"width": 1720, "height": 1080})
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.on("console", lambda msg: errors.append(msg.text) if msg.type == "error" else None)
        page.route("http://civic.test/**", route_asset)
        page.set_content(html, wait_until="domcontentloaded")
        page.get_by_test_id("start-city").click()
        page.wait_for_function("() => !!window.__civicApp")
        page.wait_for_timeout(150)

        page.evaluate("""
        async () => {
          const { SimulationCore } = await import('http://civic.test/src/simulation/core/SimulationCore.js');
          const { TerrainGrid } = await import('http://civic.test/src/world/terrain/TerrainGrid.js');
          const width=40,height=24;
          const cells=Array.from({length:width*height},()=>({elevation:.5,water:false,buildable:true,biome:'grass'}));
          const app=window.__civicApp;
          app.core=new SimulationCore({terrain:new TerrainGrid(width,height,cells),seed:4242,startingFunds:1000000});
          // A fixture replaces the live region directly; reset its camera before UI input.
          app.centerMap();
          app.core.clock.setSpeed(0);
          await app.renderer.preloadAssets();
          await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
        }
        """)

        metrics = page.evaluate("""() => {
          const r=window.__civicApp.renderer;
          return {tileWidth:r.tileWidth,tileHeight:r.tileHeight,zoom:r.zoom,turn:r.quarterTurns,diagnostics:r.assetDiagnostics()};
        }""")
        assert metrics["tileWidth"] == 64
        assert metrics["tileHeight"] == 32
        assert metrics["zoom"] == 1
        assert metrics["turn"] == 0
        assert metrics["diagnostics"] == []

        # Direct edits on a paused city still invalidate the right retained layer.
        cache = page.evaluate("""async () => {
          const {core, renderer} = window.__civicApp;
          const settle = () => new Promise(resolve =>
            requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve))));
          const before = renderer.debugSceneStats();
          await settle();
          const idle = renderer.debugSceneStats();
          core.paintZone([{x:2,y:2}], 'industrial');
          await settle();
          const zoned = renderer.debugSceneStats();
          core.zoning.clear(2, 2);
          renderer.pan(-9000, 0);
          await settle();
          const offscreen = renderer.debugSceneStats();
          renderer.pan(9000, 0);
          await settle();
          return {before, idle, zoned, offscreen, returned: renderer.debugSceneStats()};
        }""")
        assert cache["idle"]["renderedFrames"] == cache["before"]["renderedFrames"], cache
        assert 0 < cache["before"]["visibleTerrainChunks"] <= cache["before"]["terrainChunks"], cache
        assert cache["zoned"]["zoningRebuilds"] == cache["before"]["zoningRebuilds"] + 1, cache
        assert cache["zoned"]["objectRebuilds"] == cache["before"]["objectRebuilds"], cache
        assert cache["offscreen"]["visibleTerrainChunks"] == 0, cache
        assert cache["returned"]["visibleTerrainChunks"] == cache["before"]["visibleTerrainChunks"], cache
        assert cache["returned"]["terrainRebuilds"] == cache["before"]["terrainRebuilds"], cache

        construction = page.evaluate("""async () => {
          const {core, renderer} = window.__civicApp;
          const settle = () => new Promise(resolve =>
            requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve))));
          core.buildings.restore([{
            id: 'smoke:construction', lotId: 'smoke:lot', x: 2, y: 2,
            definitionId: 'residential_apartment', zone: 'residential',
            status: 'construction', constructionStartedTick: 0, completionTick: 100
          }]);
          await settle();
          const count = () => renderer.debugSceneStats().objectRebuilds;
          const site = count();
          core.clock.restore(14, 0);
          await settle();
          const stillSite = count();
          core.clock.restore(15, 0);
          await settle();
          const foundation = count();
          core.buildings.restore([]);
          core.clock.restore(0, 0);
          return {site, stillSite, foundation};
        }""")
        assert construction["site"] == construction["stillSite"], construction
        assert construction["foundation"] == construction["site"] + 1, construction

        page.locator('[data-testid="tool-zone-residential"]').click()
        x, y = page_point(page, 6, 6)
        page.mouse.click(x, y)
        assert page.evaluate("() => window.__civicApp.core.zoning.get(6,6)") == "residential"

        page.keyboard.press("e")
        assert page.evaluate("() => window.__civicApp.renderer.quarterTurns") == 1
        page.locator('[data-testid="tool-zone-commercial"]').click()
        # Rotation keeps the viewport anchored. Pan the target away from the dock
        # before exercising the real canvas pointer-to-cell path.
        page.evaluate("""() => window.__civicApp.focusMapCell(7, 6)""")
        x, y = page_point(page, 7, 6)
        assert page.evaluate("([x,y]) => document.elementFromPoint(x,y)?.id", [x, y]) == "world"
        page.mouse.click(x, y)
        assert page.evaluate("() => window.__civicApp.core.zoning.get(7,6)") == "commercial"

        page.locator('[data-testid="tool-road-local"]').click()
        # The HUD floats over the full-bleed map; centre the drag area so no panel covers it.
        page.evaluate("""() => {
          const app=window.__civicApp;
          const p=app.renderer.worldToCanvas(5.5,4.5,app.core);
          const rect=document.querySelector('#world').getBoundingClientRect();
          app.renderer.pan(rect.width*.5-p.x,rect.height*.45-p.y);
        }""")
        page.wait_for_timeout(60)
        sx, sy = page_point(page, 3, 3)
        ex, ey = page_point(page, 8, 6)
        page.mouse.move(sx, sy)
        page.mouse.down()
        page.mouse.move(ex, ey, steps=8)
        page.mouse.up()
        expected = {(x, 3) for x in range(3, 9)} | {(8, y) for y in range(4, 7)}
        roads = page.evaluate("() => window.__civicApp.core.roads.list().map(r=>[r.x,r.y])")
        road_set = {tuple(item) for item in roads}
        assert expected.issubset(road_set), (expected, road_set)

        # Drag backwards across a road on the rotated map. Cancel once before applying.
        page.locator('[data-testid="tool-zone-industrial"]').click()
        previous_zones = page.evaluate("() => window.__civicApp.core.zoning.list()")
        for cancel in (True, False):
            page.mouse.move(*page_point(page, 6, 4))
            page.mouse.down()
            page.mouse.move(*page_point(page, 4, 2), steps=4)
            assert "6 to zone, 3 skipped" in page.locator("[data-tool-hint]").text_content()
            assert page.evaluate("() => window.__civicApp.core.zoning.list()") == previous_zones
            if cancel:
                page.keyboard.press("Escape")
            page.mouse.up()
            if cancel:
                assert page.evaluate("() => window.__civicApp.core.zoning.list()") == previous_zones
        assert page.evaluate("""() => {
          const zones = window.__civicApp.core.zoning;
          return [4,5,6].every(x => zones.get(x,2)==='industrial' && !zones.get(x,3) && zones.get(x,4)==='industrial');
        }""")
        page.keyboard.press("2")
        page.keyboard.press("Shift+ArrowDown")
        page.keyboard.press("Enter")
        assert page.evaluate("() => [4,5].every(x => window.__civicApp.core.zoning.get(x,2)==='commercial')")

        before = page.evaluate("""() => ({
          roads: JSON.stringify(window.__civicApp.core.roads.list()),
          zoning: JSON.stringify(window.__civicApp.core.zoning.list()),
          p: window.__civicApp.renderer.worldToCanvas(6,6,window.__civicApp.core)
        })""")
        page.evaluate("() => window.__civicApp.renderer.pan(45,-25)")
        after_pan = page.evaluate("""() => ({
          roads: JSON.stringify(window.__civicApp.core.roads.list()),
          zoning: JSON.stringify(window.__civicApp.core.zoning.list()),
          p: window.__civicApp.renderer.worldToCanvas(6,6,window.__civicApp.core)
        })""")
        assert before["roads"] == after_pan["roads"]
        assert before["zoning"] == after_pan["zoning"]
        assert before["p"] != after_pan["p"]

        page.evaluate("() => window.__civicApp.renderer.zoomBy(1.12,400,300)")
        zoom = page.evaluate("() => window.__civicApp.renderer.zoom")
        assert 0.45 <= zoom <= 2.5

        page.locator('[data-testid="traffic-overlay"]').select_option("congestion")
        page.wait_for_timeout(50)
        page.locator('[data-testid="economy-overlay"]').select_option("jobs")
        page.wait_for_timeout(50)
        page.locator('[data-testid="land-housing-overlay"]').select_option("affordability")
        page.wait_for_timeout(50)
        assert page.locator('[data-testid="traffic-overlay"]').input_value() == "none"
        assert page.locator('[data-testid="economy-overlay"]').input_value() == "none"

        page.locator('[data-testid="save"]').click()
        page.evaluate("() => window.__civicApp.core.paintZone([{x:10,y:10}],'industrial')")
        assert page.evaluate("() => window.__civicApp.core.zoning.get(10,10)") == "industrial"
        page.locator('[data-testid="load"]').click()
        page.wait_for_timeout(50)
        assert page.evaluate("() => window.__civicApp.core.zoning.get(10,10) ?? null") is None
        assert page.evaluate("() => window.__civicApp.core.zoning.get(6,6)") == "residential"

        browser.close()

    if errors:
        raise AssertionError("browser errors: " + repr(errors))
    print("ISOMETRIC_PASS_A_SMOKE_PASS", {"metrics": metrics, "roads": len(roads), "zoom": zoom})


if __name__ == "__main__":
    main()
