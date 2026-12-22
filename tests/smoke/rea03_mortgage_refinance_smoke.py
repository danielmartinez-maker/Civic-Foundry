"""Exercise actual residential refinance controls and save reload at two sizes."""
from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright
from phase7_land_housing_smoke import DIST, route_asset


def main() -> None:
    html = (DIST / "index.html").read_text().replace(
        "<head>", '<head><base href="http://civic.test/">', 1,
    )
    errors: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.getenv("CIVIC_FOUNDRY_CHROMIUM"),
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route("http://civic.test/**", route_asset)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            ready = page.evaluate("""async () => {
              const { SimulationCore } = await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const { TerrainGrid } = await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const app = window.__civicApp;
              const width = 68, height = 30;
              const cells = Array.from({length:width*height}, () => ({elevation:0.5,water:false,buildable:true,biome:'grass'}));
              const core = new SimulationCore({terrain:new TerrainGrid(width,height,cells),startingFunds:8000000,seed:77});
              core.setDevelopmentPolicy({densityBonus:1,permittingCostReduction:0.5});
              core.buildRoad(Array.from({length:width},(_,x)=>({x,y:12})), 'arterial');
              for (const x of [4,10,16,22,28,34,40,46,52,58,64]) {
                core.placeUtility(x % 4 === 0 ? 'water' : 'power',x,13);
                core.placeUtility('landfill',x+1,13);
              }
              for (let x=3;x<width-3;x++) core.paintZone([{x,y:11}],x%4!==1?'residential':x%8===1?'industrial':'commercial');
              const previous = core.developerMarket.snapshotState();
              core.developerMarket.restoreState({
                commitments: previous.commitments,
                developers: previous.developers.map(item=>({...item,availableCapital:20000000,maxConcurrentProjects:30,hurdleRate:0.01})),
              });
              core.step(1500);
              core.clock.setSpeed(0);
              const homes = core.residentialUnitStock();
              const home = homes.find(row=>row.states.owner_occupied>0);
              if (!home) throw new Error('fixture has no owner-occupied homes');
              const building = core.buildings.getById(home.buildingId);
              const appraisal = core.housingTenureSnapshot.byBuilding[home.buildingId].impliedPurchasePrice;
              core.mortgages.payOffBuilding(home.buildingId,core.realEstate);
              core.mortgages.cycle({
                tick:core.clock.tick,
                marketRate:core.housingTenureSnapshot.marketInterestRate+0.05,
                sales:[{buildingId:home.buildingId,units:1,pricePerUnit:Math.round(Math.min(60000,appraisal)*100)}],
                ownedHomes:new Map(homes.map(row=>[row.buildingId,row.states.owner_occupied])),
                buyerMix:{lower:0,middle:0,upper:1},
                ledger:core.realEstate,
              });
              app.core = core;
              app.selected = {x:building.x,y:building.y};
              app.renderInspector();
              const loan=core.mortgages.snapshot().loans.find(item=>item.buildingId===home.buildingId);
              return {id:loan.loanId,buildingId:home.buildingId,x:building.x,y:building.y,balance:loan.balance,cash:core.treasury.balance};
            }""")
            detail = page.locator("#inspector-content")
            expect(detail).to_contain_text("Estimated equity across financed homes")
            expect(detail).to_contain_text("0 of 1 underwater")
            expect(detail).to_contain_text("not a missed-payment or foreclosure assessment")
            panel = page.get_by_test_id("mortgage-refinance")
            expect(panel.get_by_text("projected interest saved")).to_have_count(0)
            page.get_by_text("Mortgage refinance", exact=True).click()
            expect(panel).to_contain_text("projected interest saved")
            action = panel.get_by_role("button", name=f"Refinance {ready['id']}")
            action.focus()
            page.keyboard.press("Enter")
            expect(page.locator("#notification")).to_contain_text("Mortgage refinanced. No cash out.")
            expect(panel.locator("summary")).to_be_focused()
            expect(panel).to_contain_text("The current market cannot lower this rate.")
            after = page.evaluate("""state => {
              const core=window.__civicApp.core;
              const loans=core.mortgages.snapshot().loans.filter(l=>l.buildingId===state.buildingId);
              return {loan:loans[0], count:loans.length, cash:core.treasury.balance, ledgerCents:core.realEstate.ledgerTotalCents()};
            }""", ready)
            assert after["count"] == 1 and after["loan"]["loanId"] != ready["id"]
            assert after["loan"]["balance"] == ready["balance"]
            assert after["cash"] == ready["cash"] and after["ledgerCents"] == 0
            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            assert page.evaluate("""loan=>window.__civicApp.core.mortgages.snapshot().loans.find(l=>l.loanId===loan.loanId)""", after["loan"]) == after["loan"]
            page.evaluate("""s=>{const app=window.__civicApp;app.selected={x:s.x,y:s.y};app.renderInspector()}""", ready)
            expect(detail).to_contain_text("Estimated equity across financed homes")
            expect(detail).to_contain_text("0 of 1 underwater")
            page.close()
            print("REA03_MORTGAGE_REFINANCE_SMOKE_PASS", width, height)
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
