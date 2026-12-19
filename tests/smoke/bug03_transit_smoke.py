"""Play through stop placement, mode-aware routes and service input validation."""
from __future__ import annotations

import os

from playwright.sync_api import sync_playwright

from isometric_pass_a_smoke import page_point, route_asset


def main() -> None:
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.getenv("CIVIC_FOUNDRY_CHROMIUM"),
            args=["--no-sandbox", "--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
        )
        for width, height in ((1600, 1000), (1024, 650)):
            page = browser.new_page(viewport={"width": width, "height": height}, reduced_motion="reduce")
            errors: list[str] = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route("http://civic.test/**", route_asset)
            page.goto("http://civic.test/", wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("!!window.__civicApp")
            find = page.get_by_test_id
            find("speed-0").click()
            page.evaluate("""async () => {
              const { SimulationCore } = await import('/src/simulation/core/SimulationCore.js');
              const { TerrainGrid } = await import('/src/world/terrain/TerrainGrid.js');
              const app = window.__civicApp;
              const cells = Array.from({length: 448}, () => ({
                elevation: .5, water: false, buildable: true, biome: 'grass'
              }));
              app.core = new SimulationCore({
                terrain: new TerrainGrid(28, 16, cells), seed: 108, startingFunds: 500000
              });
              const city = app.core;
              app.centerMap();
              city.clock.setSpeed(0);
              city.buildRoad(Array.from({length: 13}, (_, i) => ({x: 8+i, y: 8})), 'local');
              await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
            }""")

            tool = find("tool-transit-stop")
            hint = "vacant buildable tile next to a road"
            assert hint in page.locator("#tool-help-transit-stop").inner_text()
            assert hint in (tool.get_attribute("data-tooltip") or "")
            tool.click()
            page.mouse.click(*page_point(page, 11, 8))
            assert page.evaluate("window.__civicApp.core.transit.listStops().length") == 0
            page.mouse.click(*page_point(page, 11, 7))
            assert page.evaluate("window.__civicApp.core.transit.listStops().length") == 1
            surface1, metro, surface2 = page.evaluate("""() => {
              const app = window.__civicApp;
              const city = app.core;
              city.transit.placeStop('metro_station', 15, 7, city.treasury);
              city.transit.placeStop('surface_stop', 18, 7, city.treasury);
              app.renderTransitPanel();
              return city.transit.listStops().map(stop => stop.id);
            }""")

            find("tab-transit").click()
            find("create-transit-line").click()
            assert find("transit-origin").input_value() == surface1
            assert find("transit-destination").input_value() == surface2
            assert find("transit-destination").locator("option").evaluate_all("els => els.map(el => el.value)") == [surface1, surface2]
            find("set-transit-route").click()
            assert page.evaluate("window.__civicApp.core.transit.listLines()[0].stopIds") == [surface1, surface2]

            def apply_settings(headway: str, fare: str, fleet: str, enabled: bool) -> list:
                for name, value in (("headway", headway), ("fare", fare), ("fleet", fleet)):
                    find("transit-" + name).fill(value)
                find("transit-enabled").set_checked(enabled)
                find("apply-transit-config").click()
                return page.evaluate("""() => {
                  const city = window.__civicApp.core;
                  const line = city.transit.listLines()[0];
                  const ops = city.mobility.operations.peekLineWithVehicles(line.id, city.mobility.vehicles);
                  return [line.headwayTicks, line.fare, ops.fleetLimit, line.enabled];
                }""")

            assert apply_settings("100", "3", "7", True) == [100, 3, 7, True]
            assert apply_settings("", "", "", False) == [100, 3, 7, True]
            assert apply_settings("125", "4", "51", False) == [100, 3, 7, True]
            assert apply_settings("21", "0", "0", True) == [21, 0, 0, True]
            find("transit-mode").select_option("metro")
            find("create-transit-line").click()
            assert find("transit-destination").locator("option").evaluate_all("els => els.map(el => el.value)") == [metro]
            assert find("set-transit-route").is_disabled()
            assert "two metro stations" in find("transit-route-help").inner_text()
            assert not errors, errors
            print(f"PASS BUG-03 transit controls at {width}×{height}")
            page.close()
        browser.close()


if __name__ == "__main__":
    main()
