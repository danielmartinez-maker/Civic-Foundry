from __future__ import annotations
import os
from playwright.sync_api import expect, sync_playwright
from env01_seasonal_heat_smoke import DIST, ORIGIN, serve_build

def main():
    html = (DIST / "index.html").read_text().replace("<head>", f'<head><base href="{ORIGIN}/">', 1)
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.getenv("CIVIC_FOUNDRY_CHROMIUM"), args=["--no-sandbox", "--disable-dev-shm-usage"])
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            errors = []
            page.on("pageerror", lambda err: errors.append(str(err)))
            page.route(ORIGIN + "/**", serve_build)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("!!window.__civicApp")
            page.evaluate("""async () => {
              const [{SimulationCore}, {TerrainGrid}, {serializeCore}] = await Promise.all([
                import('http://civic.test/src/simulation/core/SimulationCore.js'),
                import('http://civic.test/src/world/terrain/TerrainGrid.js'),
                import('http://civic.test/src/save/save.js'),
              ]);
              const app = window.__civicApp;
              const terrain = new TerrainGrid(6, 5, Array.from({length:30}, () => ({ elevation:.5, water:false, buildable:true, biome:'grass' })));
              app.core = new SimulationCore({terrain, seed:17});
              app.core.clock.setSpeed(0);
              if (!app.core.buildRoad([{x:2,y:2}], 'local').ok) throw Error('road fixture');
              window.surfaceSave = () => JSON.stringify(serializeCore(app.core));
            }""")
            baseline = page.evaluate("surfaceSave()")
            page.get_by_test_id("tab-city").click()
            page.get_by_text("Storm surface impact", exact=True).press("Enter")
            form = page.get_by_role("form", name="Storm impact comparison")
            form.get_by_label("Tile X").fill("2")
            form.get_by_label("Tile Y").fill("2")
            button = form.get_by_role("button", name="Compare surfaces")
            button.press("Enter")
            result = page.get_by_test_id("storm-surface-result")
            expect(result).to_contain_text("100% → 0% sealed")
            expect(result).to_contain_text("City runoff: 410.4 → 378.0 m³")
            expect(button).to_be_focused()
            assert page.evaluate("surfaceSave()") == baseline
            form.get_by_label("Tile X").fill("999")
            button.press("Enter")
            expect(result).to_contain_text("outside the current map")
            assert page.evaluate("surfaceSave()") == baseline
            assert not errors, errors
            print("ENV05_SURFACE_IMPACT_SMOKE_PASS", width, height)
            page.close()
        browser.close()

if __name__ == "__main__":
    main()
