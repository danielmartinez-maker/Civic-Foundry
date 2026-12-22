from __future__ import annotations

import mimetypes
import os
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[2] / "dist"
ORIGIN = "http://civic.test"


def serve_build(route):
    path = (DIST / urlparse(route.request.url).path.lstrip("/")).resolve()
    if DIST not in path.parents or not path.is_file():
        route.abort()
        return
    route.fulfill(
        body=path.read_bytes(),
        content_type=mimetypes.guess_type(path.name)[0] or "application/octet-stream",
    )


def main() -> None:
    html = (DIST / "index.html").read_text().replace(
        "<head>", f'<head><base href="{ORIGIN}/">', 1
    )
    errors: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.getenv("CIVIC_FOUNDRY_CHROMIUM"),
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", serve_build)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            points = page.evaluate("""async () => {
              const { SimulationCore } = await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const { TerrainGrid } = await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const width=28, height=16;
              const terrain = new TerrainGrid(width,height,Array.from({length:width*height},
                () => ({elevation:.5,water:false,buildable:true,biome:'grass'})));
              const app = window.__civicApp;
              const core = app.core = new SimulationCore({ terrain, seed:17, startingFunds:500000 });
              core.clock.restore(369, 0);
              if (!core.buildRoad([{x:9,y:8},{x:10,y:8},{x:11,y:8}], 'local').ok) throw Error('road fixture');
              if (!core.placeUtility('power', 10, 9).ok) throw Error('power fixture');
              core.paintZone([{x:10,y:7}], 'residential');
              const lot = core.lots.list().find(row => row.x === 10 && row.y === 7);
              if (!lot) throw Error('housing fixture');
              core.buildings.restore([{ id:`building:${lot.id}`, lotId:lot.id, x:10,y:7,
                zone:'residential', definitionId:'residential_cottage', status:'occupied',
                constructionStartedTick:0, completionTick:0 }]);
              core.step(1);
              app.tools.setTool('inspect');
              app.focusMapCell(10, 7);
              await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
              const canvas = document.querySelector('#world').getBoundingClientRect();
              const point = (x,y) => {
                const hit = app.renderer.worldToCanvas(x,y,core);
                return { x:canvas.left+hit.x, y:canvas.top+hit.y };
              };
              return { open:point(7,7), home:point(10,7), demand:core.utilitySnapshot.power.demand };
            }""")
            assert points["demand"] > 6, points
            is_canvas = "p => document.elementFromPoint(p.x, p.y)?.id === 'world'"
            assert page.evaluate(is_canvas, points["open"]), points["open"]
            page.mouse.click(**points["open"])
            inspector = page.locator("#inspector-content")
            expect(inspector).to_contain_text("Season: summer")
            expect(inspector).to_contain_text("Developed: 0%")
            assert page.evaluate(is_canvas, points["home"]), points["home"]
            page.mouse.click(**points["home"])
            expect(inspector).to_contain_text("Developed: 44%")
            expect(inspector).to_contain_text("Cooling load: +")
            expect(inspector).to_contain_text("Power service: 100%")
            copy_before = inspector.inner_text()
            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            reloaded_home = page.evaluate("""async () => {
              const app = window.__civicApp;
              app.focusMapCell(10, 7);
              await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
              const hit = app.renderer.worldToCanvas(10, 7, app.core);
              const canvas = document.querySelector('#world').getBoundingClientRect();
              return {x:canvas.left + hit.x, y:canvas.top + hit.y};
            }""")
            assert page.evaluate(is_canvas, reloaded_home), reloaded_home
            page.mouse.click(**reloaded_home)
            expect(inspector).to_have_text(copy_before, use_inner_text=True)
            assert page.evaluate("window.__civicApp.core.utilitySnapshot.power.demand") == points["demand"]
            print("ENV01_SEASONAL_HEAT_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
