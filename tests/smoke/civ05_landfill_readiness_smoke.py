"""Exercise the landfill-readiness layer at wide and compact browser sizes."""
from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright
from isometric_visual_smoke import DIST, route_asset

ORIGIN = "http://civic.test"


def main() -> None:
    html = (DIST / "index.html").read_text().replace(
        "<head>", f'<head><base href="{ORIGIN}/">', 1
    )
    with sync_playwright() as p:
        browser = p.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"),
            headless=True,
            args=["--no-sandbox", "--disable-dev-shm-usage", "--use-gl=angle",
                  "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", route_asset)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            own_id = page.evaluate("""async () => {
              const { SimulationCore } = await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const { TerrainGrid } = await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const app = window.__civicApp;
              const w = 18, h = 18;
              const cells = Array.from({length:w*h}, () => ({
                elevation:.5, water:false, buildable:true, biome:'grass'
              }));
              const city = new SimulationCore({terrain:new TerrainGrid(w,h,cells),startingFunds:500000});
              app.core = city;
              city.clock.setSpeed(0);
              if (!city.buildRoad([{x:4,y:8},{x:5,y:8}], 'local').ok ||
                  !city.placeServiceFacility('landfill',4,7).ok) throw new Error('bad depot fixture');
              await app.renderer.preloadAssets();
              return city.services.getAt(4,7).id;
            }""")
            selector = page.get_by_test_id("service-overlay")
            legend = page.locator("#overlay-legend")
            before = page.evaluate("""async () => {
              const {serializeCore} = await import('http://civic.test/src/save/save.js');
              return JSON.stringify(serializeCore(window.__civicApp.core));
            }""")
            selector.select_option("landfill-readiness")
            expect(legend).to_contain_text("no spare room after diversion")
            expect(legend).to_contain_text("not a closure approval")
            after = page.evaluate("""async () => {
              const {serializeCore} = await import('http://civic.test/src/save/save.js');
              return JSON.stringify(serializeCore(window.__civicApp.core));
            }""")
            assert after == before

            # Placing a second depot while paused updates replacement headroom
            # by facility revision rather than waiting for a simulation tick.
            placed = page.evaluate("() => window.__civicApp.core.placeServiceFacility('landfill',5,7).ok")
            assert placed
            expect(legend).to_contain_text("150000 spare elsewhere")
            expect(legend).to_contain_text("No modeled storage blocker")
            page.evaluate("""id => {
              const city = window.__civicApp.core;
              if (!city.civicInstitutions.deliverWaste(id, 12)) throw new Error('fixture unload rejected');
              city.step(10);
            }""", own_id)
            expect(legend).to_contain_text("12/150000 deposited")
            expect(legend).to_contain_text("buried waste remains")
            selector.select_option("garbage")
            expect(legend).to_contain_text("Garbage cleanliness")
            assert not page.evaluate("() => window.__civicApp.renderer.assetDiagnostics()")
            assert not errors, errors
            print("CIV05_LANDFILL_READINESS_SMOKE_PASS", width, height)
            page.close()
        browser.close()


if __name__ == "__main__":
    main()
