"""Exercise the production landfill decommission control, not a test-only UI."""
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
        point = page.evaluate("""async () => {
            const {SimulationCore} = await import('/src/simulation/core/SimulationCore.js');
            const {TerrainGrid} = await import('/src/world/terrain/TerrainGrid.js');
            const app = window.__civicApp;
            const terrain = new TerrainGrid(28, 16, Array.from({length:448},()=>({elevation:.5,water:false,buildable:true,biome:'grass'})));
            const city = app.core = new SimulationCore({terrain, startingFunds:500000});
            city.clock.setSpeed(0);
            city.buildRoad(Array.from({length:12},(_,i)=>({x:i+6,y:7})), 'collector');
            if (!city.placeServiceFacility('landfill', 11, 6).ok || !city.placeServiceFacility('landfill', 14, 6).ok) throw Error('fixture');
            city.civicInstitutions.restore({lastShiftTick:0,facilities:city.services.listFacilities().map(({id})=>({facilityId:id,staff:5,condition:100,fleetCondition:100}))});
            city.serviceVehicles.syncFleet(city.services);
            app.tools.setTool('inspect');
            app.focusMapCell(11,6);
            await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
            const p=app.renderer.worldToCanvas(11,6,city), r=document.querySelector('#world').getBoundingClientRect();
            return {x:p.x+r.left,y:p.y+r.top};
        }""")
        page.mouse.click(point["x"], point["y"])
        action = page.get_by_test_id("decommission-landfill")
        expect(action).to_be_enabled()
        action.focus()
        page.keyboard.press("Enter")
        expect(page.locator("#notification")).to_contain_text("Empty landfill decommissioned.")
        expect(action).to_have_count(0)
        assert page.evaluate("() => !window.__civicApp.core.services.getAt(11,6) && !!window.__civicApp.core.services.getAt(14,6)")
        page.evaluate("() => window.__civicApp.save()")
        expect(page.locator("#notification")).to_contain_text("City saved")
        page.evaluate("() => window.__civicApp.load()")
        expect(page.locator("#notification")).to_contain_text("City loaded")
        assert page.evaluate("() => !window.__civicApp.core.services.getAt(11,6) && !!window.__civicApp.core.services.getAt(14,6)")
        assert not errors, errors
        print("CIV05_DECOMMISSION_PASS", width, height)
        page.close()
    browser.close()
