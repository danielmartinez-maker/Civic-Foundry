from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright

from trn02_turn_restrictions_smoke import DIST, ORIGIN, route_asset


def main() -> None:
    html = (DIST / "index.html").read_text().replace(
        "<head>", f'<head><base href="{ORIGIN}/">', 1,
    )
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
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            hit = page.evaluate("""async () => {
              const {SimulationCore}=await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const {TerrainGrid}=await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const app=window.__civicApp, w=28, h=16;
              const flat=new TerrainGrid(w,h,Array.from({length:w*h},()=>
                ({elevation:.5,water:false,buildable:true,biome:'grass'})));
              app.core=new SimulationCore({terrain:flat,seed:108,startingFunds:500000});
              app.centerMap();
              app.core.clock.setSpeed(0);
              if(!app.core.buildRoad([{x:11,y:7},{x:12,y:7},{x:13,y:7}],'local').ok)
                throw Error('fixture road');
              app.tools.setTool('inspect');
              await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
              const p=app.renderer.worldToCanvas(12,7,app.core);
              const canvas=document.querySelector('#world').getBoundingClientRect();
              return {x:canvas.left+p.x,y:canvas.top+p.y,cash:app.core.treasury.balance};
            }""")
            page.mouse.click(hit["x"], hit["y"])
            panel = page.get_by_test_id("road-work-zones")
            expect(panel).to_contain_text("Keeps 60% of approach capacity")
            preview = panel.get_by_role("button", name="Preview closure toward (13, 7)")
            preview.focus()
            page.keyboard.press("Enter")
            expect(panel).to_contain_text("Outbound: no alternate road path.")
            expect(panel).to_contain_text("Inbound: no alternate road path.")
            panel.get_by_label("Work zone duration").select_option("10")
            start = panel.get_by_role("button", name="Start work toward (13, 7)")
            start.focus()
            page.keyboard.press("Enter")
            clear = panel.get_by_role("button", name="Clear work toward (13, 7)")
            expect(clear).to_be_focused()
            expect(panel).to_contain_text("active until tick 10")
            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            state = page.evaluate("""() => {
              const core=window.__civicApp.core;
              const link=core.roadWorksAt(12,7).find(row=>row.x===13);
              return {end:link.endTick,cash:core.treasury.balance,multiplier:core.transportation3R.incidentCapacityMultipliers()[link.segmentId]};
            }""")
            assert state == {"end": 10, "cash": hit["cash"], "multiplier": .6}
            if not panel.is_visible():
                page.mouse.click(hit["x"], hit["y"])
            expect(clear).to_be_visible()
            page.evaluate("() => window.__civicApp.core.clock.setSpeed(4)")
            expect(start).to_be_visible()
            page.evaluate("() => window.__civicApp.core.clock.setSpeed(0)")
            expect(panel).not_to_contain_text("active until tick 10")
            print("TRN06_ROAD_WORK_ZONES_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
