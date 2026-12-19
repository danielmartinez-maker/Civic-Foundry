from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright
from phase5_smoke import DIST, route_asset


def main() -> None:
    html = (DIST / "index.html").read_text().replace(
        "<head>", '<head><base href="http://civic.test/">', 1,
    )
    errors: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            headless=True,
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM", "/usr/bin/chromium"),
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route("http://civic.test/**", route_asset)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            hits = page.evaluate("""async () => {
              const { SimulationCore } = await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const { TerrainGrid } = await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const app = window.__civicApp;
              const terrain = new TerrainGrid(28, 16, Array.from({length: 28 * 16}, () =>
                ({elevation: .5, water: false, buildable: true, biome: 'grass'})));
              const city = new SimulationCore({terrain, seed: 108, startingFunds: 500000});
              app.core = city;
              city.clock.setSpeed(0);
              const road = city.buildRoad(Array.from({length: 13}, (_, i) => ({x: 8 + i, y: 8})), 'local');
              const a = city.transit.placeStop('surface_stop', 11, 7, city.treasury);
              const b = city.transit.placeStop('surface_stop', 18, 7, city.treasury);
              if (!road.ok || !a.ok || !b.ok || !city.placeTransitDepot('bus_depot', 13, 9).ok)
                throw new Error('could not build transit fixture');
              const line = city.transit.createLine('bus', 'Crosstown');
              if (!city.transit.setLineStops(line, [a.id, b.id]).ok || !city.transit.setEnabled(line, true))
                throw new Error('could not run Crosstown');
              city.transit.setHeadway(line, 30);
              city.mobility.operations.setFleetLimit(line, 1);
              city.step(1);
              app.renderTransitPanel(line);
              app.tools.setTool('inspect');
              app.focusMapCell(12, 8);
              await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
              const toScreen = (x, y) => {
                const p = app.renderer.worldToCanvas(x, y, city);
                const rect = document.querySelector('#world').getBoundingClientRect();
                return {x: rect.left + p.x, y: rect.top + p.y};
              };
              return {stop: toScreen(11, 7), depot: toScreen(13, 9)};
            }""")
            inspector = page.locator("#inspector-content")
            is_canvas = "p => document.elementFromPoint(p.x, p.y)?.id === 'world'"
            assert page.evaluate(is_canvas, hits["stop"]), hits["stop"]
            page.mouse.click(**hits["stop"])
            expect(inspector).to_contain_text("Boarding: Crosstown · forward · closes in 6 ticks")
            assert page.evaluate(is_canvas, hits["depot"]), hits["depot"]
            page.mouse.click(**hits["depot"])
            expect(inspector).to_contain_text("Line dispatch (all depots and contract units)")
            expect(inspector).to_contain_text("Next scheduled dispatch: tick 31")
            page.get_by_test_id("tab-transit").click()
            page.get_by_test_id("inspect-transit-line").press("Enter")
            expect(inspector).to_contain_text("Next scheduled dispatch: tick 31")
            expect(inspector).to_contain_text("Fleet limit reached")
            page.evaluate("window.__civicApp.core.step(30)")
            page.get_by_test_id("inspect-transit-line").press("Enter")
            expect(inspector).to_contain_text("Waiting slots: 1 · oldest due at tick 31")
            expect(inspector).to_contain_text("Next scheduled dispatch: tick 61")
            print("MOB06_TRANSFER_WINDOW_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
