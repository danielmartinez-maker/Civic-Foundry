from __future__ import annotations

import mimetypes
import os
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[2] / "dist"
ORIGIN = "http://civic.test"


def route_asset(route) -> None:
    path = (DIST / (urlparse(route.request.url).path.lstrip("/") or "index.html")).resolve()
    if DIST not in path.parents or not path.is_file():
        route.abort()
        return
    route.fulfill(
        status=200,
        body=path.read_bytes(),
        content_type=mimetypes.guess_type(path.name)[0] or "application/octet-stream",
    )


def main() -> None:
    errors: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"),
            headless=True,
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", route_asset)
            page.goto(ORIGIN + "/", wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            hit = page.evaluate("""async () => {
                const {SimulationCore} = await import('/src/simulation/core/SimulationCore.js');
                const {TerrainGrid} = await import('/src/world/terrain/TerrainGrid.js');
                const app = window.__civicApp;
                const w = 28, h = 16;
                const terrain = new TerrainGrid(w, h, Array.from({length:w*h}, () =>
                    ({elevation:.5, water:false, buildable:true, biome:'grass'})));
                app.core = new SimulationCore({terrain, seed:108, startingFunds:500000});
                app.core.clock.setSpeed(0);
                if (!app.core.buildRoad([{x:11,y:7},{x:12,y:7},{x:13,y:7}], 'local').ok) throw Error('fixture road');
                if (!app.core.placeServiceFacility('fire_station', 11, 6).ok) throw Error('fixture station');
                const id = app.core.services.getAt(11, 6).id;
                app.core.civicInstitutions.syncFacilities();
                window.setFixtureCondition = (condition) => {
                    const snapshot = app.core.civicInstitutions.snapshot();
                    app.core.civicInstitutions.restore({...snapshot, facilities: [
                        {facilityId:id, staff:12, condition, fleetCondition:30},
                    ]});
                    app.core.serviceVehicles.syncFleet(app.core.services);
                };
                window.setFixtureCondition(60);
                if (!app.core.treasury.tryDebit(app.core.treasury.balance - 12000, 'fixture: earmarked funds')) throw Error('fixture cash');
                app.tools.setTool('inspect');
                app.focusMapCell(11, 6);
                await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                const point = app.renderer.worldToCanvas(11, 6, app.core);
                const rect = document.querySelector('#world').getBoundingClientRect();
                return {x:rect.left + point.x, y:rect.top + point.y, id};
            }""")
            assert page.evaluate("p => document.elementFromPoint(p.x, p.y)?.id === 'world'", hit), hit
            page.mouse.click(hit["x"], hit["y"])
            inspector = page.locator("#inspector-content")
            overhaul = page.get_by_test_id("service-renewal-building")
            replace = page.get_by_test_id("service-renewal-fleet")
            expect(inspector).to_contain_text("Building condition: 60% · fleet 30%")
            expect(overhaul).to_have_text("Overhaul building for $4,000")
            expect(overhaul).to_have_accessible_description("Effective capacity 1.6 → 2.0. Future restocking: 19 → 15 ticks.")
            expect(replace).to_have_text("Replace fleet for $10,000")
            page.evaluate("window.setFixtureCondition(59)")
            overhaul.press("Enter")
            expect(page.locator("#notification")).to_contain_text("Renewal quote changed")
            expect(overhaul).to_have_text("Overhaul building for $4,100")
            expect(overhaul).to_be_focused()
            assert page.evaluate("window.__civicApp.core.treasury.balance") == 12_000

            overhaul.press("Space")
            expect(page.locator("#notification")).to_contain_text("Building overhauled for $4,100")
            expect(inspector).to_contain_text("Building condition: 100% · fleet 30%")
            expect(replace).to_be_disabled()
            expect(replace).to_have_accessible_description("Crewed vehicles 1 → 2. Future restocking: 15 → 10 ticks. Insufficient funds.")
            expect(page.locator("#facility-renewal-heading")).to_be_focused()
            assert page.evaluate("window.__civicApp.core.clock.speed") == 0
            assert page.evaluate("window.__civicApp.core.treasury.balance") == 7_900

            page.evaluate("window.__civicApp.core.treasury.credit(3000, 'fixture: budget allocation')")
            assert page.evaluate("p => document.elementFromPoint(p.x, p.y)?.id === 'world'", hit), hit
            page.mouse.click(hit["x"], hit["y"])
            expect(replace).to_be_enabled()
            replace.press("Enter")
            expect(page.locator("#notification")).to_contain_text("Fleet replaced for $10,000")
            expect(inspector).to_contain_text("Building condition: 100% · fleet 100%")
            expect(inspector).to_contain_text("Active vehicles: 2 of 2 in service")
            assert page.evaluate("window.__civicApp.core.treasury.balance") == 900

            page.get_by_test_id("save").click()
            page.reload(wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            saved = page.evaluate("""id => {
                const core = window.__civicApp.core;
                return {condition: core.civicInstitutions.record(id), available: core.serviceVehicles.availableVehicleIds(id).length,
                        balance: core.treasury.balance, debits: core.treasury.transactions.slice(-3).map(row => row.amount)};
            }""", hit["id"])
            assert saved == {"condition": {"facilityId": hit["id"], "condition": 100, "fleetCondition": 100, "staff": 12},
                             "available": 2, "balance": 900, "debits": [-4100, 3000, -10000]}
            print("CIV02_CAPITAL_RENEWAL_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
