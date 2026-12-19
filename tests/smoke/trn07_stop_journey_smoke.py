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
              const terrain = new TerrainGrid(28, 16, Array.from({length: 28 * 16}, (_, index) =>
                ({elevation: index === 7 * 28 + 11 ? .53 : .5, water: false, buildable: true, biome: 'grass'})));
              const city = new SimulationCore({terrain, seed: 108, startingFunds: 500000});
              app.core = city;
              app.centerMap();
              city.clock.setSpeed(0);
              const road = city.buildRoad(Array.from({length: 13}, (_, i) => ({x: 8 + i, y: 8})), 'local');
              if (city.paintZone([{x: 9, y: 7}, {x: 20, y: 7}], 'residential').painted !== 2)
                throw new Error('could not zone parcel journey fixture');
              const a = city.transit.placeStop('surface_stop', 11, 7, city.treasury);
              const b = city.transit.placeStop('surface_stop', 18, 7, city.treasury);
              if (!road.ok || !a.ok || !b.ok || !city.placeTransitDepot('bus_depot', 13, 9).ok)
                throw new Error('could not build transit fixture');
              const line = city.transit.createLine('bus', 'Crosstown');
              if (!city.transit.setLineStops(line, [a.id, b.id]).ok || !city.transit.setEnabled(line, true))
                throw new Error('could not run Crosstown');
              city.transit.setHeadway(line, 30);
              city.transit.setFare(line, 1.75);
              city.mobility.operations.setFleetLimit(line, 1);
              city.step(1);
              app.renderTransitPanel(line);
              app.tools.setTool('inspect');
              await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
              const toScreen = (x, y) => {
                const p = app.renderer.worldToCanvas(x, y, city);
                const rect = document.querySelector('#world').getBoundingClientRect();
                return {x: rect.left + p.x, y: rect.top + p.y};
              };
              return {stop: toScreen(11, 7), parcel: toScreen(9, 7), line, destination: b.id};
            }""")
            inspector = page.locator("#inspector-content")
            page.mouse.click(**hits["stop"])
            estimate = inspector.get_by_role("button", name="Estimate journey")
            expect(estimate).to_be_disabled()
            select = inspector.get_by_label("Destination")
            select.select_option(hits["destination"])
            before = page.evaluate("""async () => {
              const { serializeCore } = await import('http://civic.test/src/save/save.js');
              return JSON.stringify(serializeCore(window.__civicApp.core));
            }""")
            estimate.press("Enter")
            result = inspector.get_by_test_id("stop-journey-result")
            expect(result).to_contain_text("Board Crosstown at (11, 7)")
            expect(result).to_contain_text("Get off at (18, 7)")
            expect(result).to_contain_text("$1.75")
            expect(result).to_contain_text("not a live arrival")
            expect(estimate).to_be_focused()
            expect(inspector).to_contain_text("Low-gradient approaches: 0 of 1")
            expect(inspector).to_contain_text("Shared boarding limit: 140 passengers per tick")
            expect(inspector).to_contain_text("Onboard load at stop:")
            low_grade = inspector.get_by_role("checkbox", name="Low-gradient stop approaches only")
            low_grade.press("Space")
            expect(low_grade).to_be_checked()
            estimate.press("Enter")
            expect(result).to_contain_text("No low-gradient street connection")
            expect(result).to_contain_text("station interiors are not assessed")
            low_grade.press("Space")
            expect(low_grade).not_to_be_checked()
            estimate.press("Enter")
            expect(result).to_contain_text("Board Crosstown at (11, 7)")
            after = page.evaluate("""async () => {
              const { serializeCore } = await import('http://civic.test/src/save/save.js');
              return JSON.stringify(serializeCore(window.__civicApp.core));
            }""")
            assert before == after
            page.evaluate("(line) => window.__civicApp.core.transit.setEnabled(line, false)", hits["line"])
            estimate.press("Enter")
            expect(result).to_contain_text("No route between these stops")
            page.mouse.click(**hits["parcel"])
            parcel_form = inspector.get_by_role("form", name="Parcel journey estimate")
            parcel_form.get_by_label("Destination X").fill("20")
            parcel_form.get_by_label("Destination Y").fill("7")
            before_parcel = page.evaluate("""async () => {
              const { serializeCore } = await import('http://civic.test/src/save/save.js');
              return JSON.stringify(serializeCore(window.__civicApp.core));
            }""")
            parcel_form.get_by_role("button", name="Estimate journey").click()
            expect(parcel_form.get_by_test_id("parcel-journey-result")).to_contain_text("walking")
            expect(parcel_form.get_by_test_id("parcel-journey-result")).to_contain_text("Cycling: 110 m")
            expect(parcel_form.get_by_test_id("parcel-journey-result")).to_contain_text("step-free access is not assessed")
            after_parcel = page.evaluate("""async () => {
              const { serializeCore } = await import('http://civic.test/src/save/save.js');
              return JSON.stringify(serializeCore(window.__civicApp.core));
            }""")
            assert before_parcel == after_parcel
            assert page.evaluate("() => window.__civicApp.core.bulldozeAt(15, 8).ok")
            parcel_form.get_by_role("button", name="Estimate journey").press("Enter")
            expect(parcel_form.get_by_test_id("parcel-journey-result")).to_contain_text(
                "Cycling: no connected local or collector route"
            )
            print("TRN07_STOP_JOURNEY_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
