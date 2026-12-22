from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright
from wld01_terrain_smoke import DIST, ORIGIN, route_asset


def main() -> None:
    html = (DIST / "index.html").read_text().replace("<head>", f'<head><base href="{ORIGIN}/">', 1)
    errors: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"), headless=True)
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", route_asset)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            hit = page.evaluate("""async () => {
              const {SimulationCore}=await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const {TerrainGrid}=await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const {serializeCore}=await import('http://civic.test/src/save/save.js');
              const app=window.__civicApp;
              app.core=new SimulationCore({terrain:new TerrainGrid(8,6,Array.from({length:48},()=>({elevation:.5,water:false,buildable:true,biome:'grass'}))),seed:31,startingFunds:100000});
              app.core.clock.setSpeed(0); app.centerMap(); app.tools.setTool('inspect');
              await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
              const p=app.renderer.worldToCanvas(3,3,app.core), rect=document.querySelector('#world').getBoundingClientRect();
              return {x:rect.left+p.x,y:rect.top+p.y,before:JSON.stringify(serializeCore(app.core))};
            }""")
            page.mouse.click(hit["x"], hit["y"])
            inspector = page.locator("#inspector-content")
            expect(inspector).to_contain_text("Ground material: loam")
            expect(inspector).to_contain_text("In-place upper stratum: 1800.0 m³")
            expect(inspector).to_contain_text("Dry excavation envelope: 1800.0 m³ to 2.000 m")
            expect(inspector).to_contain_text("Drainage outlet:")
            expect(inspector).to_contain_text("not proven reserves or extraction permission")
            after = page.evaluate("""async () => {
              const {serializeCore}=await import('http://civic.test/src/save/save.js');
              return JSON.stringify(serializeCore(window.__civicApp.core));
            }""")
            assert after == hit["before"]
            page.locator('[data-action="apply-terrain-sculpt"]').press("Enter")
            expect(inspector).to_contain_text("In-place upper stratum: 2700.0 m³")
            expect(inspector).to_contain_text("Dry excavation envelope: 2700.0 m³ to 3.000 m")
            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            assert page.evaluate("window.__civicApp.core.world.geologicalSurveyAt(3,3).inPlaceVolumeM3") == 2700
            print("WLD02_SURVEYS_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
