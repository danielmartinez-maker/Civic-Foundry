from __future__ import annotations

import mimetypes
import os
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[2] / "dist"
ORIGIN = "http://civic.test"


def route_asset(route):
    path = (DIST / urlparse(route.request.url).path.lstrip("/")).resolve()
    if DIST not in path.parents or not path.is_file():
        route.abort()
        return
    route.fulfill(status=200, body=path.read_bytes(),
                  content_type=mimetypes.guess_type(path.name)[0] or "application/octet-stream")


def main() -> None:
    html = (DIST / "index.html").read_text().replace("<head>", f'<head><base href="{ORIGIN}/">', 1)
    errors: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"), headless=True)
        for width, height, regional in [(1600, 1000, False), (1024, 650, False), (1600, 1000, True)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", route_asset)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            hit = page.evaluate("""async regional => {
              const {SimulationCore}=await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const {TerrainGrid}=await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const app=window.__civicApp;
              const terrain=new TerrainGrid(28,16,Array.from({length:448},()=>({elevation:.5,water:false,buildable:true,biome:'grass'})));
              app.core=regional ? new SimulationCore({width:120,height:72,seed:42,startingFunds:100000,worldConfig:{preset:'plain'}})
                : new SimulationCore({terrain,seed:108,startingFunds:100000});
              const x=regional?60:11,y=regional?36:7;
              const oldHeight=app.core.world.terrainSampleAt(x,y).elevationMeters;
              const quote=app.core.quoteTerrainSculpt({x,y,radius:0,operation:'raise',amountMeters:1});
              if (!quote.ok) throw new Error(quote.reason);
              app.core.clock.setSpeed(0); app.centerMap(); app.tools.setTool('inspect');
              await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
              const p=app.renderer.worldToCanvas(x,y,app.core);
              const canvas=document.querySelector('#world').getBoundingClientRect();
              return {x:canvas.left+p.x,y:canvas.top+p.y,cellX:x,cellY:y,oldHeight,cost:quote.cost};
            }""", regional)
            page.mouse.click(hit["x"], hit["y"])
            form = page.locator("[data-terrain-sculpt-form]")
            expect(form).to_be_visible()
            amount = form.locator('[data-terrain-field="amountMeters"]')
            apply = form.locator('[data-action="apply-terrain-sculpt"]')
            if not regional:
                expect(form.locator("[data-terrain-quote]")).to_contain_text("900.000 m³ fill")
            amount.fill("")
            expect(apply).to_be_disabled()
            assert page.evaluate("window.__civicApp.core.treasury.balance") == 100000
            amount.fill("1")
            expect(amount).to_be_focused()
            expect(apply).to_be_enabled()
            before = page.evaluate("window.__civicApp.renderer.debugSceneStats().terrainRebuilds")
            apply.press("Enter")
            if not regional:
                expect(page.locator("#inspector-content")).to_contain_text("51.000 m")
            assert page.evaluate("window.__civicApp.core.treasury.balance") == 100000 - hit["cost"]
            page.wait_for_function("n => window.__civicApp.renderer.debugSceneStats().terrainRebuilds === n+1", arg=before)
            page.wait_for_timeout(100)
            assert page.evaluate("window.__civicApp.renderer.debugSceneStats().terrainRebuilds") == before + 1
            assert page.evaluate("window.__civicApp.core.clock.tick") == 0
            expect(page.locator('[data-action="apply-terrain-sculpt"]')).to_be_focused()
            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            saved_height = page.evaluate("p => window.__civicApp.core.world.terrainSampleAt(p.cellX,p.cellY).elevationMeters", hit)
            assert abs(saved_height - hit["oldHeight"] - 1) <= 0.000501
            assert page.evaluate("window.__civicApp.core.world.terrainEditRevision") == 1
            print("WLD01_TERRAIN_SMOKE_PASS", width, height, "generated120x72" if regional else "flat28x16")
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
