"""Verify the live Economy drawer's spoilage projection across saves."""
from __future__ import annotations

import os
from playwright.sync_api import expect, sync_playwright
from env01_seasonal_heat_smoke import ORIGIN, serve_build


def main() -> None:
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
            page.goto(f"{ORIGIN}/index.html", wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            page.evaluate("""async () => {
              const [{SimulationCore}, {TerrainGrid}] = await Promise.all([
                import('http://civic.test/src/simulation/core/SimulationCore.js'),
                import('http://civic.test/src/world/terrain/TerrainGrid.js'),
              ]);
              const app = window.__civicApp;
              const terrain = new TerrainGrid(12, 8, Array.from({length: 96},
                () => ({elevation: .5, water: false, buildable: true, biome: 'grass'})));
              const core = app.core = new SimulationCore({terrain, seed: 77, startingFunds: 1e6});
              core.clock.setSpeed(0);
              if (!core.buildRoad(Array.from({length: 12}, (_, x) => ({x, y: 4})), 'collector').ok)
                throw Error('street fixture');
              core.paintZone([{x: 4, y: 3}], 'commercial');
              core.step(49);
              const lot = core.lots.list().find(({x, y}) => x === 4 && y === 3);
              if (!lot) throw Error('commercial lot fixture');
              const building = {
                id: 'building:' + lot.id, lotId: lot.id, x: 4, y: 3,
                zone: 'commercial', definitionId: 'commercial_shop',
                status: 'occupied', constructionStartedTick: 0, completionTick: 0,
              };
              core.buildings.restore([...core.buildings.list(), building]);
              const firm = {
                id: 'firm:1', buildingId: building.id, zone: 'commercial',
                archetype: 'retail_local', status: 'operating', jobCapacity: 8,
                filledJobs: 0, vacancies: 8, productivity: 1, cashHealth: .7,
                consecutiveLossCycles: 0, consecutiveRecoveryCycles: 0,
                formationTick: 0, lastOperatingMargin: 0,
              };
              core.economyDomain.firms.restoreState({firms: [firm], nextId: 2});
              core.economyDomain.inventories.syncFirm(firm);
              core.economyDomain.inventories.seed(firm.id, 'consumer_goods', 40);
              core.firmAccounts.open(firm);
            }""")
            economy = page.get_by_test_id("tab-economy")
            economy.click()
            projection = page.locator(".economy-row").filter(has_text="Projected stock spoilage")
            expect(projection).to_contain_text("0.40 units if stock is unchanged · every 50 ticks")
            page.get_by_test_id("save").click()
            expect(page.locator("#notification")).to_contain_text("City saved")
            page.evaluate("window.__civicApp.core.step(101)")
            economy.click()
            economy.click()
            expect(projection).to_contain_text("0.39 units if stock is unchanged · every 50 ticks")
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            expect(projection).to_contain_text("0.40 units if stock is unchanged · every 50 ticks")
            print("ECO03_STOCK_SPOILAGE_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
