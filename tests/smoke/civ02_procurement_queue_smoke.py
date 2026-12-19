"""Exercise read-only capital planning and the handoff to the existing facility Inspector."""
import os
from playwright.sync_api import expect, sync_playwright
from civ02_capital_renewal_smoke import ORIGIN, route_asset

with sync_playwright() as playwright:
    browser = playwright.chromium.launch(executable_path=os.getenv("CIVIC_FOUNDRY_CHROMIUM"), args=["--no-sandbox", "--disable-dev-shm-usage"])
    for width, height in [(1600, 1000), (1024, 650)]:
        page = browser.new_page(viewport={"width": width, "height": height})
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.route(ORIGIN + "/**", route_asset)
        page.goto(ORIGIN + "/", wait_until="domcontentloaded")
        page.get_by_test_id("start-city").click()
        page.wait_for_function("() => !!window.__civicApp")
        before = page.evaluate("""async () => {
            const {SimulationCore} = await import('/src/simulation/core/SimulationCore.js');
            const {TerrainGrid} = await import('/src/world/terrain/TerrainGrid.js');
            const app = window.__civicApp;
            const terrain = new TerrainGrid(28, 16, Array.from({length:448},()=>({elevation:.5,water:false,buildable:true,biome:'grass'})));
            const city = app.core = new SimulationCore({terrain, startingFunds:500000});
            city.clock.setSpeed(0);
            if (!city.buildRoad(Array.from({length:12},(_,i)=>({x:i+6,y:7})), 'collector').ok ||
                !city.placeServiceFacility('fire_station', 11, 6).ok) throw Error('fixture');
            city.civicInstitutions.restore({lastShiftTick:0,facilities:city.services.listFacilities().map(({id})=>({facilityId:id,staff:12,condition:65,fleetCondition:100}))});
            city.serviceVehicles.syncFleet(city.services);
            app.tools.setTool('inspect');
            app.applyCell({x:10,y:6});
            return city.treasury.balance;
        }""")
        page.get_by_text("Service district comparison", exact=True).click()
        queue = page.get_by_test_id("service-procurement")
        expect(queue).to_contain_text("Showing 1 of 1 eligible assets")
        expect(queue).to_contain_text("Affordable individually")
        queue.get_by_label("Include all districts").check()
        page.get_by_role("button", name="Refresh district report").click()
        expect(queue).to_contain_text("Showing 1 of 1 eligible assets")
        button = queue.get_by_role("button", name="Inspect Fire Station (11, 6)")
        button.focus()
        page.keyboard.press("Enter")
        expect(page.get_by_text("Capital renewal", exact=True)).to_be_visible()
        assert page.evaluate("() => window.__civicApp.core.treasury.balance") == before
        assert not errors, errors
        print("CIV02_PROCUREMENT_QUEUE_PASS", width, height)
        page.close()
    browser.close()
