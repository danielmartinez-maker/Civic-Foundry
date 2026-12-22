from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright

from env01_seasonal_heat_smoke import DIST, ORIGIN, serve_build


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
            page.evaluate("""async () => {
              const modules = await Promise.all([
                import('http://civic.test/src/simulation/core/SimulationCore.js'),
                import('http://civic.test/src/world/terrain/TerrainGrid.js'),
                import('http://civic.test/src/save/save.js'),
              ]);
              const [{SimulationCore}, {TerrainGrid}, {serializeCore}] = modules;
              const width=28, height=16;
              const terrain = new TerrainGrid(width,height,Array.from({length:width*height},
                () => ({elevation:.5,water:false,buildable:true,biome:'grass'})));
              const app = window.__civicApp;
              const core = app.core = new SimulationCore({terrain,seed:17,startingFunds:500000});
              core.clock.restore(369, 0);
              if (!core.buildRoad([{x:9,y:8},{x:10,y:8},{x:11,y:8}], 'local').ok) throw Error('road fixture');
              if (!core.placeUtility('power', 10, 9).ok) throw Error('power fixture');
              core.paintZone([{x:10,y:7}], 'residential');
              const lot = core.lots.list().find(row => row.x === 10 && row.y === 7);
              if (!lot) throw Error('housing fixture');
              core.buildings.restore([{id:'building:'+lot.id,lotId:lot.id,x:10,y:7,
                zone:'residential',definitionId:'residential_cottage',status:'occupied',
                constructionStartedTick:0,completionTick:0}]);
              core.step(1);
              window.readClimateFixture = () => JSON.stringify(serializeCore(app.core));
            }""")
            before = page.evaluate("readClimateFixture()")
            page.get_by_test_id("tab-city").click()
            page.get_by_test_id("climate-scenario-toggle").press("Enter")
            form = page.get_by_role("form", name="Climate scenario comparison")
            x = form.get_by_label("Tile X")
            y = form.get_by_label("Tile Y")
            x.fill("10")
            y.fill("7")
            form.get_by_label("Horizon").select_option("50")
            form.get_by_label("Path").select_option("high")
            compare = form.get_by_role("button", name="Compare warming")
            compare.press("Enter")
            result = page.get_by_test_id("climate-scenario-result")
            expect(result).to_contain_text("Tile (10, 7) at tick 30370")
            expect(result).to_contain_text("High warming (+5.0 °C imposed warming)")
            expect(result).to_contain_text("Modeled cooling demand:")
            expect(result).to_contain_text("No grid allocation is run.")
            expect(compare).to_be_focused()
            high = result.inner_text()
            form.get_by_label("Path").select_option("baseline")
            expect(result).to_contain_text("Run the comparison again")
            compare.press("Enter")
            expect(result).to_contain_text("Unforced baseline (+0.0 °C imposed warming)")
            form.get_by_label("Path").select_option("high")
            compare.press("Enter")
            assert result.inner_text() == high
            assert page.evaluate("readClimateFixture()") == before

            x.fill("999")
            compare.press("Enter")
            expect(result).to_contain_text("outside the map")
            x.fill("0")
            y.fill("0")
            compare.press("Enter")
            expect(result).to_contain_text("No occupied home or business")

            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            expect(result).to_contain_text("Run a new comparison after loading a city.")
            x.fill("10")
            y.fill("7")
            compare.press("Enter")
            assert result.inner_text() == high
            assert page.evaluate("readClimateFixture()") == before
            print("ENV07_CLIMATE_SCENARIO_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
