"""Exercise relative noise in the production occupied-building Inspector."""
import os

from playwright.sync_api import expect, sync_playwright
from civ02_capital_renewal_smoke import ORIGIN, route_asset

with sync_playwright() as playwright:
    browser = playwright.chromium.launch(
        executable_path=os.getenv("CIVIC_FOUNDRY_CHROMIUM"),
        args=["--no-sandbox", "--disable-dev-shm-usage"],
    )
    for width, height in [(1600, 1000), (1024, 650)]:
        page = browser.new_page(viewport={"width": width, "height": height})
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.route(ORIGIN + "/**", route_asset)
        page.goto(ORIGIN + "/", wait_until="domcontentloaded")
        page.get_by_test_id("start-city").click()
        page.wait_for_function("() => !!window.__civicApp")
        page.evaluate("""async () => {
          const {SimulationCore} = await import('/src/simulation/core/SimulationCore.js');
          const {TerrainGrid} = await import('/src/world/terrain/TerrainGrid.js');
          const app=window.__civicApp;
          const terrain=new TerrainGrid(20,14,Array.from({length:280},()=>({elevation:.5,water:false,buildable:true,biome:'grass'})));
          const city=app.core=new SimulationCore({terrain,startingFunds:500000});
          city.clock.setSpeed(0);
          if(!city.buildRoad(Array.from({length:12},(_,i)=>({x:i+3,y:7})),'collector').ok) throw Error('road fixture');
          if(city.paintZone([{x:8,y:6}],'residential').painted!==1) throw Error('zone fixture');
          city.buildings.restore([{id:'building:lot:8,6',lotId:'lot:8,6',x:8,y:6,zone:'residential',
            definitionId:'residential_cottage',status:'occupied',constructionStartedTick:0,completionTick:0}]);
          city.rebuildCadastreFromLegacyState();
          city.transportationGraph.rebuildIfNeeded(city.roads);
          city.traffic.edgeMetrics=[];
          app.tools.setTool('inspect');
        }""")

        def inspect():
            hit = page.evaluate("""async () => {
              const app=window.__civicApp;app.focusMapCell(8,6);
              await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
              const point=app.renderer.worldToCanvas(8,6,app.core),rect=document.querySelector('#world').getBoundingClientRect();
              return [point.x+rect.left,point.y+rect.top];
            }""")
            page.mouse.click(*hit)

        inspect()
        detail = page.locator("#inspector-content")
        expect(detail).to_contain_text("waiting for a matching traffic snapshot")
        page.evaluate("""() => {
          const city=window.__civicApp.core,graph=city.transportationGraph;
          const edge=graph.outgoingEdges(graph.findNodeAt(8,7).id)[0];
          city.traffic.refreshMetrics(graph, {[edge.id]:20});
        }""")
        inspect()
        expect(detail).to_contain_text("simulation estimate, not dB")
        expect(detail).to_contain_text("Strongest nearby road segment")
        assert not errors, errors
        print("ENV02_ROAD_NOISE_SMOKE_PASS", width, height)
        page.close()
    browser.close()
