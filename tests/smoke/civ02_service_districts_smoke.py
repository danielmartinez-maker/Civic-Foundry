from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright

from civ02_capital_renewal_smoke import ORIGIN, route_asset


def main() -> None:
    errors: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"), headless=True,
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", route_asset)
            page.goto(ORIGIN + "/", wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            fixture = page.evaluate("""async () => {
                const { SimulationCore } = await import('/src/simulation/core/SimulationCore.js');
                const { serializeCore } = await import('/src/save/save.js');
                const app = window.__civicApp;
                const core = new SimulationCore({
                    seed: 123, width: 32, height: 20, startingFunds: 500000,
                    worldConfig: { preset: 'rolling_uplands' },
                });
                core.clock.setSpeed(0);
                const road = core.buildRoad(Array.from({length: 7}, (_, i) => ({x: i + 2, y: 2})), 'local');
                const built = core.placeServiceFacility('fire_station', 2, 1);
                if (!road.ok || !built.ok) throw Error('district fixture construction failed');
                const station = core.services.getAt(2, 1);
                core.civicInstitutions.syncFacilities();
                const snapshot = core.civicInstitutions.snapshot();
                core.civicInstitutions.restore({...snapshot, facilities: [
                    {facilityId: station.id, staff: 12, condition: 100, fleetCondition: 100},
                ]});
                core.serviceVehicles.syncFleet(core.services);
                const target = {
                    id: 'district-smoke-home', lotId: 'lot:district-smoke-home', x: 8, y: 1,
                    zone: 'residential', definitionId: 'residential_fixture', status: 'occupied',
                    constructionStartedTick: 0, completionTick: 0,
                };
                core.buildings.restore([target]);
                core.incidents.createIncident('fire', target, 0.8, 0, core.serviceDispatch);
                core.step(10);
                app.core = core;
                app.tools.setTool('inspect');
                app.focusMapCell(8, 1);
                window.districtSave = () => JSON.stringify(serializeCore(core));
                window.districtBaseline = window.districtSave();
                await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                const point = app.renderer.worldToCanvas(8, 1, core);
                const rect = document.querySelector('#world').getBoundingClientRect();
                return {x: rect.left + point.x, y: rect.top + point.y, sender: core.serviceDistrictIdAt(2, 1)};
            }""")
            assert page.evaluate("p => document.elementFromPoint(p.x, p.y)?.id === 'world'", fixture)
            page.mouse.click(fixture["x"], fixture["y"])
            expect(page.locator("#inspector-content")).to_contain_text("Fire response: cross-district mutual aid")
            disclosure = page.get_by_test_id("service-districts")
            assert disclosure.get_attribute("open") is None
            disclosure.locator("summary").press("Enter")
            report = page.get_by_test_id("service-district-report")
            expect(report).to_contain_text("Fire: 78% measured access")
            expect(report).to_contain_text("1 from other districts")
            page.get_by_test_id("service-district-select").select_option(fixture["sender"])
            expect(report).to_contain_text("Fire: no measured load. 1 facility, 12 staff, 2.0 effective capacity")
            expect(report).to_contain_text("1 sent out")
            page.get_by_role("button", name="Refresh district report").press("Space")
            expect(report).to_contain_text("1 sent out")
            assert page.evaluate("window.districtBaseline === window.districtSave()")
            print("CIV02_SERVICE_DISTRICTS_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
