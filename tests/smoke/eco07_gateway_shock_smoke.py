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
              if(!app.core.buildRoad([{x:0,y:7},{x:1,y:7},{x:2,y:7}],'local').ok)
                throw Error('fixture road');
              app.core.step(1);
              app.tools.setTool('inspect');
              await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
              const p=app.renderer.worldToCanvas(0,7,app.core);
              const canvas=document.querySelector('#world').getBoundingClientRect();
              return {x:canvas.left+p.x,y:canvas.top+p.y,cash:app.core.treasury.balance};
            }""")
            page.mouse.click(hit["x"], hit["y"])
            panel = page.get_by_test_id("road-work-zones")
            inspector = page.locator("#inspector-content")
            expect(inspector).to_contain_text("Outside road connection")
            expect(inspector).not_to_contain_text("Supply shock")
            panel.get_by_label("Work zone duration").select_option("120")
            panel.get_by_role("button", name="Start work toward (1, 7)").press("Enter")
            expect(inspector).to_contain_text("limit new imports to 36 units")
            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            if not panel.is_visible():
                page.mouse.click(hit["x"], hit["y"])
            expect(inspector).to_contain_text("limit new imports to 36 units")
            panel.get_by_role("button",name="Clear work toward (1, 7)").press("Enter")
            expect(inspector).not_to_contain_text("Supply shock")
            print("ECO07_GATEWAY_SHOCK_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
