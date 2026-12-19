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
            result = page.evaluate("""async () => {
              const {SimulationCore} = await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const {TerrainGrid} = await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const {serializeCore,hydrateCore} = await import('http://civic.test/src/save/save.js');
              return ['local','arterial'].map(type => {
                const terrain = new TerrainGrid(18,6,Array.from({length:108},() =>
                  ({elevation:.5,water:false,buildable:true,biome:'grass'})));
                const core = new SimulationCore({terrain,seed:41,startingFunds:1000000});
                if (!core.buildRoad(Array.from({length:16},(_,x)=>({x:x+1,y:2})),type).ok)
                  throw new Error('road fixture rejected');
                core.personTrips.generate = () => [{
                  id:'bike-1', sourceTripId:'bike-source', originBuildingId:'a',
                  destinationBuildingId:'b', originRoadNodeId:'n:2,2', destinationRoadNodeId:'n:16,2',
                  departureTick:100, travelerWeight:20, purpose:'commute'
                }];
                core.step(100);
                const decisions = core.mobility.snapshotState().decisions;
                const cycles = core.mobility.streetJourneys().filter(x => x.mode === 'cycle');
                const saved = serializeCore(core);
                return {weighted:decisions.reduce((sum,d)=>sum+d.travelerWeight,0),
                        cycles:cycles.length, saveMatches:JSON.stringify(serializeCore(hydrateCore(saved)))===JSON.stringify(saved)};
              });
            }""")
            assert result[0]["cycles"] > 0 and result[1]["cycles"] == 0, result
            assert all(abs(row["weighted"] - 20) < 1e-9 and row["saveMatches"] for row in result), result
            print("MOB04_SHARED_STREET_SMOKE_PASS", width, height, result)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
