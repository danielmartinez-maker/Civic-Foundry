"""Exercise actual intermodal routes through the production stop Inspector."""
import os

from playwright.sync_api import expect, sync_playwright
from civ02_capital_renewal_smoke import ORIGIN, route_asset


def main() -> None:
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
            point = page.evaluate("""async () => {
              const { SimulationCore } = await import('/src/simulation/core/SimulationCore.js');
              const { TerrainGrid } = await import('/src/world/terrain/TerrainGrid.js');
              const app = window.__civicApp;
              const terrain = new TerrainGrid(28, 16, Array.from({length:448}, () =>
                ({elevation:.5, water:false, buildable:true, biome:'grass'})));
              const city = app.core = new SimulationCore({terrain, startingFunds:500000});
              city.clock.setSpeed(0);
              const road = city.buildRoad(Array.from({length:12}, (_,i)=>({x:i+6,y:7})), 'collector');
              if (!road.ok) throw Error('road fixture failed');
              const place = (type,x,y) => {
                const result = city.transit.placeStop(type,x,y,city.treasury);
                if (!result.ok || !result.id) throw Error('stop fixture failed');
                return result.id;
              };
              const a = place('surface_stop',8,6), b = place('surface_stop',11,6);
              const c = place('metro_station',11,8), d = place('metro_station',15,8);
              const bus = city.transit.createLine('bus','Feeder');
              const metro = city.transit.createLine('metro','Rapid');
              for (const [line, from, to] of [[bus,a,b],[metro,c,d]]) {
                city.transit.setLineStops(line,[from,to]);
                city.transit.setEnabled(line,true);
              }
              window.mob08Fixture = {metro};
              app.tools.setTool('inspect');
              app.focusMapCell(11,6);
              await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
              const p = app.renderer.worldToCanvas(11,6,city);
              const r = document.querySelector('#world').getBoundingClientRect();
              return {x:p.x+r.left, y:p.y+r.top};
            }""")
            page.mouse.click(point["x"], point["y"])
            action = page.get_by_role("button", name="Check intermodal transfers")
            status = page.get_by_test_id("intermodal-transfer-result")
            save = """async () => {
              const { serializeCore } = await import('/src/save/save.js');
              return JSON.stringify(serializeCore(window.__civicApp.core));
            }"""
            before = page.evaluate(save)
            action.press("Enter")
            expect(status).to_contain_text("Feeder (bus) to Rapid (metro): 16 ticks walking")
            expect(status).to_contain_text("no boarding, timing or step-free guarantee")
            assert page.evaluate(save) == before
            page.evaluate("""() => window.__civicApp.core.transit.setEnabled(window.mob08Fixture.metro,false)""")
            action.press("Enter")
            expect(status).to_contain_text("No incoming and onward rides connect different modes")
            assert not errors, errors
            print("MOB08_INTERMODAL_TRANSFER_SMOKE_PASS", width, height)
            page.close()
        browser.close()


if __name__ == "__main__":
    main()
