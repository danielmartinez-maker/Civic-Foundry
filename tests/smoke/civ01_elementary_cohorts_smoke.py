"""Exercise the built school Inspector with real household registry cohorts."""
from __future__ import annotations

import os
from playwright.sync_api import expect, sync_playwright
from civ02_capital_renewal_smoke import ORIGIN, route_asset


def main() -> None:
    errors = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"),
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", route_asset)
            page.goto(ORIGIN + "/", wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            click = page.evaluate("""async () => {
                const {SimulationCore} = await import('/src/simulation/core/SimulationCore.js');
                const {TerrainGrid} = await import('/src/world/terrain/TerrainGrid.js');
                const app = window.__civicApp;
                const terrain = new TerrainGrid(28, 16, Array.from({length:448}, () =>
                    ({elevation:.5, water:false, buildable:true, biome:'grass'})));
                const core = app.core = new SimulationCore({terrain, seed:108, startingFunds:500000});
                core.clock.setSpeed(0);
                core.buildRoad(Array.from({length:12},(_,i)=>({x:i+6,y:7})), 'local');
                if (!core.placeServiceFacility('elementary_school', 11, 6).ok) throw Error('fixture school');
                const id = core.services.getAt(11,6).id;
                core.civicInstitutions.restore({lastShiftTick:0, facilities:[
                    {facilityId:id, staff:12, condition:100, fleetCondition:100},
                ]});
                core.buildings.restore([{id:'home',lotId:'lot:home',x:13,y:6,zone:'residential',
                    definitionId:'residential_apartment',status:'occupied',constructionStartedTick:0,completionTick:0}]);
                const allocation = {buildingId:'home',band:'middle',tenure:'renter',residents:8};
                core.population.restore(8);
                core.housingRelocation.restoreState({...core.housingRelocation.snapshotState(),allocations:[allocation]});
                core.households.restore({...core.households.snapshot(),cohorts:[
                    {buildingId:'home',band:'middle',tenure:'renter',type:'family',households:2,savings:0,debt:0},
                ]});
                core.step(10);
                app.tools.setTool('inspect');
                app.focusMapCell(11, 6);
                await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                const point = app.renderer.worldToCanvas(11, 6, core);
                const rect = document.querySelector('#world').getBoundingClientRect();
                return {x:rect.left + point.x, y:rect.top + point.y};
            }""")
            page.mouse.click(click["x"], click["y"])
            expect(page.locator("#inspector-content")).to_contain_text(
                "4 enrolled of 4 housed children · 4 can reach a school"
            )
            print("CIV01_ELEMENTARY_COHORTS_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
