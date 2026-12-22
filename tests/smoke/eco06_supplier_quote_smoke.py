import os
from playwright.sync_api import expect, sync_playwright
from env01_seasonal_heat_smoke import ORIGIN, serve_build

with sync_playwright() as p:
    browser = p.chromium.launch(executable_path=os.environ["CIVIC_FOUNDRY_CHROMIUM"], args=["--no-sandbox","--disable-dev-shm-usage"])
    for width,height in [(1600,1000),(1024,650)]:
        page=browser.new_page(viewport={"width":width,"height":height})
        errors=[]
        page.on("pageerror",lambda error: errors.append(str(error)))
        page.route(ORIGIN+"/**",serve_build)
        page.goto(ORIGIN+"/index.html")
        page.get_by_test_id("start-city").click()
        page.wait_for_function("() => !!window.__civicApp")
        data=page.evaluate("""async () => {
          const app=window.__civicApp;
          const {SimulationCore}=await import('/src/simulation/core/SimulationCore.js');
          const {TerrainGrid}=await import('/src/world/terrain/TerrainGrid.js');
          const terrain=new TerrainGrid(40,24,Array.from({length:960},()=>({elevation:.5,water:false,buildable:true,biome:'grass'})));
          const city=app.core=new SimulationCore({terrain,startingFunds:1000000,seed:77});
          city.clock.setSpeed(0);
          city.buildRoad(Array.from({length:40},(_,x)=>({x,y:12})),'collector');
          for(const [from,to,zone] of [[4,12,'residential'],[22,27,'commercial'],[28,34,'industrial']])
            for(let x=from;x<=to;x++)city.paintZone([{x,y:11}],zone);
          for(const [type,positions] of [['power',[6,10,14]],['water',[18,22,26]],['landfill',[30,33,36]]])
            for(const x of positions) city.placeUtility(type,x,13);
          for(let i=0;i<6;i++){
            city.step(250);
            for(const firm of city.economyDomain.firms.list()){
              const quote=city.supplierChoice.lastSupplier(firm.id);
              const building=city.buildings.list().find(b=>b.id===firm.buildingId);
              if(quote?.components&&building)return {x:building.x,y:building.y,id:firm.id, price:quote.unitDeliveredCost.toFixed(2), basis:quote.components.bookedCommodityBasis.toFixed(2)};
            }
          }
          throw Error('no dispatch quote in established city fixture');
        }""")
        def inspect():
            hit=page.evaluate("""async ({x,y}) => {
              const app=window.__civicApp;app.tools.setTool('inspect');app.focusMapCell(x,y);
              await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
              const point=app.renderer.worldToCanvas(x,y,app.core),rect=document.querySelector('#world').getBoundingClientRect();
              return [point.x+rect.left,point.y+rect.top];
            }""",data)
            page.mouse.click(*hit)
        inspect()
        detail=page.locator("#inspector-content")
        expect(detail).to_contain_text("Last dispatched supplier")
        expect(detail).to_contain_text("selection quote $"+data["price"])
        expect(detail).to_contain_text("Commodity basis if delivered: $"+data["basis"])
        page.evaluate("() => window.__civicApp.save()")
        expect(page.locator("#notification")).to_contain_text("City saved")
        page.evaluate("() => window.__civicApp.load()")
        expect(page.locator("#notification")).to_contain_text("City loaded")
        assert page.evaluate("id=>!window.__civicApp.core.supplierChoice.lastSupplier(id)",data["id"])
        inspect()
        expect(detail).not_to_contain_text("Last dispatched supplier")
        assert not errors,errors
        print("ECO06_REAL_DISPATCH_PASS",width,height)
        page.close()
    browser.close()
