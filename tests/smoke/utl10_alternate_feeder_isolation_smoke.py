"""Exercise live alternate export controls and Save V34."""
from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright

from utl06_water_backup_smoke import ORIGIN, route_asset


with sync_playwright() as playwright:
    browser = playwright.chromium.launch(
        executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"), headless=True,
        args=["--no-sandbox", "--disable-dev-shm-usage"],
    )
    for width, height in [(1600, 1000), (1024, 650)]:
        page = browser.new_page(viewport={"width": width, "height": height})
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.route(ORIGIN + "/**", route_asset)
        page.goto(ORIGIN + "/index.html", wait_until="domcontentloaded")
        page.get_by_test_id("start-city").click()
        page.wait_for_function("() => !!window.__civicApp")
        page.evaluate("""async () => {
          const {SimulationCore}=await import('/src/simulation/core/SimulationCore.js');
          const {TerrainGrid}=await import('/src/world/terrain/TerrainGrid.js');
          const app=window.__civicApp;
          app.core=new SimulationCore({
            terrain:new TerrainGrid(16,12,Array.from({length:192},()=>
              ({elevation:.5,water:false,buildable:true,biome:'grass'}))),
            seed:51478,startingFunds:500000,
          });
          const core=app.core;
          core.clock.restore(9,0);
          for(const y of [3,5])
            if(!core.buildRoad([3,4,5].map(x=>({x,y})),'local').ok) throw Error('road');
          for(const x of [4])
            if(!core.placeUtility('power',x,4).ok) throw Error('plant');
          core.step(1);
          app.tools.setTool('inspect');
        }""")

        def inspect():
            hit = page.evaluate("""async () => {
              const app=window.__civicApp;
              app.focusMapCell(4,4);
              await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
              const p=app.renderer.worldToCanvas(4,4,app.core);
              const rect=document.querySelector('#world').getBoundingClientRect();
              return [rect.left+p.x,rect.top+p.y];
            }""")
            page.mouse.click(*hit)

        inspector = page.locator("#inspector-content")
        inspect()
        expect(inspector).to_contain_text("Alternate export enabled")
        page.get_by_role("button", name="Isolate alternate export").focus()
        page.keyboard.press("Enter")
        expect(page.get_by_role("button", name="Reconnect alternate export")).to_be_focused()
        expect(inspector).to_contain_text("pending next utility pass")
        page.get_by_test_id("save").click()
        page.get_by_test_id("load").click()
        expect(page.locator("#notification")).to_contain_text("Loaded V34")
        page.evaluate("() => window.__civicApp.core.step(10)")
        inspect()
        expect(inspector).to_contain_text("Alternate export isolated")
        expect(inspector).to_contain_text("Alternate feeder supply: 0.00")
        expect(inspector).to_contain_text("Online: 180 effective of 180 rated")
        page.get_by_role("button", name="Reconnect alternate export").click()
        expect(inspector).to_contain_text("Alternate export enabled")
        assert not errors, errors
        print("UTL10_ALTERNATE_FEEDER_ISOLATION_SMOKE_PASS", width, height)
        page.close()
    browser.close()
