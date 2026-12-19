"""Exercise the real WebGL municipal light draw, pause, and reduced-motion paths."""
from __future__ import annotations

import mimetypes
import os
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import sync_playwright

DIST = Path(__file__).resolve().parents[2] / "dist"
ORIGIN = "http://civic.test"


def route_asset(route):
    path = (DIST / urlparse(route.request.url).path.lstrip("/")).resolve()
    if DIST not in path.parents or not path.is_file():
        route.abort()
        return
    route.fulfill(status=200, body=path.read_bytes(),
                  content_type=mimetypes.guess_type(path.name)[0] or "application/octet-stream")


def main():
    html = (DIST / "index.html").read_text().replace(
        "<head>", f'<head><base href="{ORIGIN}/">', 1,
    )
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"),
            headless=True, args=["--no-sandbox", "--disable-dev-shm-usage",
                                 "--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", route_asset)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            page.evaluate("""async () => {
              const {SimulationCore}=await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const {TerrainGrid}=await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const app=window.__civicApp;
              const w=28,h=16;
              const flat=new TerrainGrid(w,h,Array.from({length:w*h},()=>
                ({elevation:.5,water:false,buildable:true,biome:'grass'})));
              const core=new SimulationCore({terrain:flat,seed:101,startingFunds:500000});
              app.core=core;
              core.clock.setSpeed(0);
              core.buildRoad(Array.from({length:8},(_,i)=>({x:10+i,y:8})), 'collector');
              core.placeServiceFacility('fire_station',11,9);
              core.serviceVehicles.syncFleet(core.services);
              core.transportationGraph.rebuildIfNeeded(core.roads);
              const [fixture]=core.serviceVehicles.listVehicles();
              const [edge]=core.transportationGraph.edges;
              if (!fixture || !edge) throw new Error('missing road/vehicle fixture');
              core.serviceVehicles.restore([{...fixture,vehicleType:'ambulance',state:'outbound',
                edgeIds:[edge.id],returnEdgeIds:[edge.id],currentEdgeIndex:0,edgeProgressTicks:0,
                currentJobId:'smoke-job',currentNodeId:edge.from,destinationNodeId:edge.to,homeNodeId:edge.from}]);
              core.step=()=>{}; // isolate presentation without advancing the synthetic dispatch.
              const renderer=app.renderer;
              await renderer.preloadAssets();
              const node=core.transportationGraph.getNode(edge.from);
              const p=renderer.worldToCanvas(node.x,node.y,core);
              const c=document.querySelector('#world').getBoundingClientRect();
              renderer.pan(c.width / 2 - p.x,c.height / 2 - p.y);
            }""")
            page.wait_for_function("() => window.__civicApp.renderer.serviceLightsVisible")
            assert page.evaluate("() => window.__civicApp.renderer.serviceLightFrame") == -1
            page.evaluate("() => window.__civicApp.core.clock.setSpeed(1)")
            frames = page.evaluate("""async () => {
              const observed=[];
              for(let i=0;i<10;i++){
                await new Promise(requestAnimationFrame);
                observed.push(window.__civicApp.renderer.serviceLightFrame);
              }
              return observed;
            }""")
            assert len({frame for frame in frames if 0 <= frame < 40}) > 1, frames
            page.emulate_media(reduced_motion="reduce")
            page.wait_for_function("() => window.__civicApp.renderer.serviceLightFrame === -1")
            page.evaluate("() => window.__civicApp.renderer.pan(9000,9000)")
            page.wait_for_function("() => !window.__civicApp.renderer.serviceLightsVisible")
            assert not errors, errors
            print("ART04_SERVICE_MOTION_SMOKE_PASS", width, height)
            page.close()
        browser.close()


if __name__ == "__main__":
    main()
