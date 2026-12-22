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
        status=200, body=path.read_bytes(),
        content_type=mimetypes.guess_type(path.name)[0] or "application/octet-stream",
    )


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
              const app=window.__civicApp;
              const w=28,h=16;
              const flat = new TerrainGrid(w,h,Array.from({length:w*h},()=>
                ({elevation:.5,water:false,buildable:true,biome:'grass'})));
              app.core=new SimulationCore({terrain:flat,seed:108,startingFunds:500000});
              // A fixture replaces the live region directly; reset its camera before UI input.
              app.centerMap();
              app.core.clock.setSpeed(0);
              const road=app.core.buildRoad([{x:11,y:7},{x:12,y:7},{x:13,y:7}],'local');
              if (!road.ok) throw new Error(road.reason);
              app.tools.setTool('inspect');
              await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
              const p=app.renderer.worldToCanvas(11,7,app.core);
              const canvas=document.querySelector('#world').getBoundingClientRect();
              return {x:canvas.left+p.x,y:canvas.top+p.y,cash:app.core.treasury.balance};
            }""")
            page.mouse.click(hit["x"], hit["y"])
            inspector = page.locator("#inspector-content")
            curb_policy = page.get_by_test_id("curb-regulation-select")
            curb_policy.select_option(label="Freight loading only")
            page.get_by_test_id("curb-regulation-apply").press("Enter")
            expect(inspector).to_contain_text("Curb parking: freight loading only")
            expect(curb_policy).to_have_value("loading")
            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            assert page.evaluate("window.__civicApp.core.curbRegulationOverrideAt(11, 7)") == "loading"
            assert page.evaluate("window.__civicApp.core.treasury.balance") == hit["cash"]
            print("TRN05_LOADING_CURBS_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
