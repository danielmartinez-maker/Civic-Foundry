"""Exercise read-only economic guidance in the real game drawer and save flow."""
from __future__ import annotations

import os
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright
from phase6_smoke import route_asset


def main() -> None:
    errors: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"),
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in ((1600, 1000), (1024, 650), (800, 600)):
            page = browser.new_page(viewport={"width": width, "height": height})
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route("http://civic.test/**", route_asset)
            page.goto("http://civic.test/", wait_until="domcontentloaded")
            page.wait_for_function("() => !!window.__civicApp")
            page.get_by_test_id("start-city").press("Enter")
            page.get_by_test_id("speed-0").click()
            page.get_by_test_id("tab-economy").press("Enter")
            advisor = page.get_by_role("region", name="Economy advisor")
            expect(advisor).to_contain_text("Build a neighborhood that can work")
            expect(advisor).to_contain_text("What to try")
            expect(advisor).to_contain_text("Watch for")
            expect(advisor).to_contain_text("50 ticks")
            expect(advisor).to_contain_text("250")
            assert advisor.locator("[data-advice]").count() == 1
            assert advisor.evaluate("el => el.scrollWidth <= el.clientWidth")
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            before = page.evaluate("""async () => {
              const {serializeCore} = await import('/src/save/save.js');
              return JSON.stringify(serializeCore(window.__civicApp.core));
            }""")
            page.get_by_test_id("economy-overlay").select_option("shortages")
            page.get_by_role("button", name="Clear layer").click()
            after = page.evaluate("""async () => {
              const {serializeCore} = await import('/src/save/save.js');
              return JSON.stringify(serializeCore(window.__civicApp.core));
            }""")
            assert after == before, "Reading advice and checking its overlay changed the simulation"

            # Reuse the canonical parcel fixture pattern, then let the real economy
            # form businesses, allocate jobs and order supplies on its normal ticks.
            page.evaluate("""async () => {
              const {SimulationCore} = await import('/src/simulation/core/SimulationCore.js');
              const {TerrainGrid} = await import('/src/world/terrain/TerrainGrid.js');
              const {BUILDING_DEFINITIONS} = await import('/src/data/buildings.js');
              const app = window.__civicApp, width = 24, height = 14;
              const terrain = new TerrainGrid(width, height, Array.from({length: width * height},
                () => ({elevation: .5, water: false, buildable: true, biome: 'grass'})));
              const core = new SimulationCore({terrain, seed: 33, startingFunds: 500000});
              if (!core.buildRoad(Array.from({length: width}, (_, x) => ({x, y: 7})), 'collector').ok)
                throw Error('fixture road');
              const sites = [[3,'residential'], [5,'residential'], [7,'residential'],
                [11,'commercial'], [13,'commercial'], [17,'industrial'], [19,'industrial']];
              for (const [x, zone] of sites) core.paintZone([{x, y: 6}], zone);
              for (const [type, x] of [['power', 4], ['water', 8], ['landfill', 14]])
                if (!core.placeUtility(type, x, 8).ok) throw Error('fixture utility');
              core.buildings.restore(sites.map(([x, zone]) => ({
                id: `building:lot:${x},6`, lotId: `lot:${x},6`, x, y: 6, zone,
                definitionId: BUILDING_DEFINITIONS[zone].id, status: 'occupied',
                constructionStartedTick: 0, completionTick: 0,
              })));
              core.rebuildCadastreFromLegacyState();
              core.population.restore(24);
              core.restoreHousingState();
              core.clock.setSpeed(0);
              core.step(500);
              app.activateCity(core);
              app.refreshActivatedCity();
            }""")
            expect(advisor.locator('[data-advice="first-business"]')).to_have_count(0)
            assert 1 <= advisor.locator("[data-advice]").count() <= 3
            assert page.evaluate("window.__civicApp.core.economyDomain.snapshot().activeFirms > 0")
            assert advisor.evaluate("el => el.scrollWidth <= el.clientWidth")
            page.get_by_test_id("save").click()
            expect(page.locator("#notification")).to_contain_text("City saved")
            expected = page.evaluate("""async () => {
              const {serializeCore} = await import('/src/save/save.js');
              const {deriveEconomyAdvice} = await import('/src/ui/EconomyPanel.js');
              const core = window.__civicApp.core;
              core.step(50);
              const advice = deriveEconomyAdvice(core.economyDomain.snapshot(core.clock.tick), core.skilledLabor.latest());
              return {save: JSON.stringify(serializeCore(core)), titles: advice.map(item => item.title)};
            }""")
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            expect(advisor).to_contain_text("Detailed labor figures are awaiting an update")
            continued = page.evaluate("""async () => {
              const {serializeCore} = await import('/src/save/save.js');
              const app = window.__civicApp;
              app.core.step(50);
              app.refreshActivatedCity();
              return JSON.stringify(serializeCore(app.core));
            }""")
            assert continued == expected["save"], "Save/load/continue diverged from the unsaved simulation"
            expect(advisor).not_to_contain_text("Detailed labor figures are awaiting an update")
            assert advisor.locator("h4").all_text_contents() == expected["titles"]
            text = advisor.text_content()
            assert advisor.evaluate("el => el.scrollWidth <= el.clientWidth")
            page.get_by_test_id("tab-economy").press("Enter")
            assert not advisor.is_visible()
            page.get_by_test_id("tab-economy").press("Enter")
            expect(advisor).to_have_text(text)
            page.screenshot(path=Path(tempfile.gettempdir()) / f"civic-economy-advisor-{width}.png")
            print("UX07_ECONOMY_ADVISOR_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
