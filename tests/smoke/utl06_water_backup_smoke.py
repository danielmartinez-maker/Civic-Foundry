from __future__ import annotations

import mimetypes
import os
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[2] / "dist"
ORIGIN = "http://civic.test"


def route_asset(route):
    path = (DIST / urlparse(route.request.url).path.lstrip("/")).resolve()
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
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"), headless=True,
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", route_asset)
            page.goto(ORIGIN + "/index.html", wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            hit = page.evaluate("""async () => {
              const {SimulationCore}=await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const {TerrainGrid}=await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const app=window.__civicApp;
              const w=40,h=12;
              const terrain=new TerrainGrid(w,h,Array.from({length:w*h},()=>
                ({elevation:.5,water:false,buildable:true,biome:'grass'})));
              const core=new SimulationCore({terrain,seed:95492,startingFunds:500000});
              core.clock.setSpeed(0);
              for (const y of [5,7]) {
                if (!core.buildRoad(Array.from({length:34},(_,i)=>({x:i+2,y})),'local').ok) throw new Error('road');
              }
              if (!core.placeUtility('water',8,4).ok || !core.placeUtility('water',18,8).ok) throw new Error('plant');
              const north=Array.from({length:32},(_,i)=>i+2).filter(x=>x!==8).slice(0,30);
              const south=Array.from({length:30},(_,i)=>i+2).filter(x=>x!==18).slice(0,28);
              const dual=Array.from({length:10},(_,i)=>i+2);
              const cells=[...north.map(x=>({x,y:4})),...dual.map(x=>({x,y:6})),...south.map(x=>({x,y:8}))];
              if (core.paintZone(cells,'residential').painted!==68) throw new Error('lots');
              core.buildings.restore(core.lots.list().map(lot=>({
                id:'building:'+lot.id,lotId:lot.id,x:lot.x,y:lot.y,zone:'residential',
                definitionId:'residential_cottage',status:'occupied',constructionStartedTick:0,completionTick:0,
              })));
              const plants=core.utilities.listFacilities();
              core.waterSupply.restore({facilities:plants.map(p=>({facilityId:p.id,storageUnits:0}))},plants);
              app.core=core;
              app.tools.setTool('inspect');
              // The test core is smaller than the real starter city. Recenter before hit testing.
              app.focusMapCell(18,8);
              await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
              const p=app.renderer.worldToCanvas(18,8,core);
              const canvas=document.querySelector('#world').getBoundingClientRect();
              return {x:canvas.left+p.x,y:canvas.top+p.y};
            }""")
            page.mouse.click(hit["x"], hit["y"])
            inspector = page.locator("#inspector-content")
            expect(inspector).to_contain_text("Water flows: pending next pass")
            page.evaluate("() => window.__civicApp.core.step(10)")
            page.mouse.click(hit["x"], hit["y"])
            expect(inspector).to_contain_text("Backup water supplied: 10 units (tick 10)")
            assert page.evaluate("() => window.__civicApp.core.utilitySnapshot.water.served") == 300
            page.get_by_test_id("save").click()
            assert page.evaluate("() => JSON.parse(localStorage.getItem('civic-foundry-save-v7')).clock.tick") == 10
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            # Load recenters on the smaller map; restore the same target pixel.
            page.evaluate("() => window.__civicApp.focusMapCell(18, 8)")
            page.mouse.click(hit["x"], hit["y"])
            expect(inspector).to_contain_text("Water flows: pending next pass")
            page.evaluate("() => window.__civicApp.core.step(10)")
            page.mouse.click(hit["x"], hit["y"])
            expect(inspector).to_contain_text("Backup water supplied: 10 units (tick 20)")
            print("UTL06_WATER_BACKUP_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
