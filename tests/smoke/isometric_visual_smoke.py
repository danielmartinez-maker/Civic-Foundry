from __future__ import annotations

import hashlib
import mimetypes
from collections import defaultdict
import pathlib
from io import BytesIO
from urllib.parse import urlparse

from PIL import Image
from playwright.sync_api import sync_playwright

ROOT = pathlib.Path(__file__).resolve().parents[2]
DIST = ROOT / "dist"
OUTPUT = ROOT / "test-artifacts" / "isometric-pass-a"


def route_asset(route, request):
    parsed = urlparse(request.url)
    rel = parsed.path.lstrip("/") or "index.html"
    path = (DIST / rel).resolve()
    if DIST.resolve() not in path.parents and path != DIST.resolve():
        route.abort()
        return
    if not path.is_file():
        route.fulfill(status=404, body="not found")
        return
    content_type = mimetypes.guess_type(path.name)[0] or "application/octet-stream"
    route.fulfill(status=200, body=path.read_bytes(), headers={"Content-Type": content_type})


def assert_screenshot_has_variance(png: bytes, scene: str) -> None:
    assert len(png) > 10_000, (scene, "screenshot unexpectedly small", len(png))
    with Image.open(BytesIO(png)) as source:
        image = source.convert("RGBA")
        width, height = image.size
        assert width > 100 and height > 100, (scene, image.size)
        step_x = max(1, width // 80)
        step_y = max(1, height // 50)
        luminance: list[float] = []
        colors: set[tuple[int, int, int]] = set()
        for y in range(step_y // 2, height, step_y):
            for x in range(step_x // 2, width, step_x):
                r, g, b, a = image.getpixel((x, y))
                if a == 0:
                    continue
                luminance.append((r + g + b) / 3)
                colors.add((r, g, b))

    assert len(luminance) > 100, (scene, "too few visible samples", len(luminance))
    assert max(luminance) - min(luminance) > 30, (scene, "insufficient luminance range", min(luminance), max(luminance))
    assert len(colors) > 20, (scene, "insufficient color variation", len(colors))


def assert_atlases_match_catalog(page) -> None:
    manifest = page.evaluate("""async () => {
      const { PASS_A_ASSET_MANIFEST } = await import('http://civic.test/src/rendering/assets/PassAAssetManifest.js');
      return PASS_A_ASSET_MANIFEST;
    }""")
    entries_by_atlas = defaultdict(list)
    for entry in manifest["entries"]:
        entries_by_atlas[entry["atlasId"]].append(entry)

    for atlas in manifest["atlases"]:
        name = atlas["atlasId"]
        with Image.open(DIST / "assets" / "atlases" / f"{name}.png") as source:
            image = source.convert("RGBA")
        assert image.size == (atlas["width"], atlas["height"]), (name, image.size)
        looks = {}
        places = set()
        for entry in entries_by_atlas[name]:
            rect = entry["sourceRect"]
            x, y, width, height = (rect[key] for key in ("x", "y", "width", "height"))
            tile = image.crop((x, y, x + width, y + height))
            assert tile.getchannel("A").getbbox(), (name, entry["assetId"], "transparent sprite")
            if entry["orientation"] != 0:
                continue
            # Compare canonical views at world zoom 1, composited against the
            # same ground so transparent RGB padding cannot distinguish looks.
            tile = tile.resize((width // 2, height // 2), Image.Resampling.LANCZOS)
            proof = Image.new("RGBA", tile.size, "#778766")
            proof.alpha_composite(tile)
            digest = hashlib.sha256(proof.tobytes()).digest()
            # Styles of a large building share one picture of its yard and of its shadow,
            # and two landfills may lie on the same earth.
            if name == "yards" or (x, y) in places:
                continue
            places.add((x, y))
            assert digest not in looks, (name, entry["assetId"], looks.get(digest), "duplicate appearance")
            looks[digest] = entry["assetId"]


def center_on(page, x: int, y: int) -> None:
    page.evaluate(
        """([x,y]) => {
          const app=window.__civicApp;
          const p=app.renderer.worldToCanvas(x,y,app.core);
          const canvas=document.querySelector('#world');
          const rect=canvas.getBoundingClientRect();
          app.renderer.pan(rect.width*.52-p.x,rect.height*.50-p.y);
        }""",
        [x, y],
    )
    page.wait_for_timeout(60)


def capture(page, name: str, x: int, y: int) -> None:
    center_on(page, x, y)
    png = page.locator("#world").screenshot(type="png")
    assert_screenshot_has_variance(png, name)
    (OUTPUT / name).write_bytes(png)


def main() -> None:
    if not (DIST / "src/main.js").is_file():
        raise RuntimeError("dist build missing; run npm run build:typescript first")
    OUTPUT.mkdir(parents=True, exist_ok=True)
    html = (DIST / "index.html").read_text().replace("<head>", '<head><base href="http://civic.test/">', 1)
    errors: list[str] = []

    with sync_playwright() as p:
        browser = p.chromium.launch(headless=True, args=["--no-sandbox", "--disable-dev-shm-usage"])
        page = browser.new_page(viewport={"width": 1720, "height": 1080})
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.on("console", lambda msg: errors.append(msg.text) if msg.type == "error" else None)
        page.route("http://civic.test/**", route_asset)
        page.set_content(html, wait_until="domcontentloaded")
        page.get_by_test_id("start-city").click()
        page.wait_for_function("() => !!window.__civicApp")
        assert_atlases_match_catalog(page)

        page.evaluate("""
        async () => {
          const { SimulationCore } = await import('http://civic.test/src/simulation/core/SimulationCore.js');
          const { TerrainGrid } = await import('http://civic.test/src/world/terrain/TerrainGrid.js');
          const app=window.__civicApp,width=40,height=24;
          const cells=Array.from({length:width*height},(_,i)=>{
            const x=i%width,y=Math.floor(i/width);
            const water=x<2 || (y<4 && x<12);
            return {elevation:water ? 0.20+x*.006 : 0.45+.12*Math.sin(x*.34)*Math.cos(y*.3),
              water,buildable:!water,biome: water?'water':i%37===0?'forest':i%53===0?'rock':'grass'};
          });
          app.core=new SimulationCore({terrain:new TerrainGrid(width,height,cells),seed:5150,startingFunds:5000000});
          // A fixture replaces the live region directly; reset its camera before UI input.
          app.centerMap();
          app.core.clock.setSpeed(0);
          const rows=[6,10,14,18];
          for(const y of rows) app.core.buildRoad(Array.from({length:35},(_,i)=>({x:i+2,y})),'local');
          app.core.buildRoad(Array.from({length:13},(_,i)=>({x:12,y:i+6})),'collector');
          app.core.buildRoad(Array.from({length:13},(_,i)=>({x:28,y:i+6})),'arterial');

          const buildings=[];
          const defs={
            residential:['residential_cottage','residential_rowhouse','residential_apartment'],
            commercial:['commercial_shop','commercial_block','commercial_office'],
            industrial:['industrial_workshop','industrial_warehouse','industrial_plant']
          };
          const zoneRows={residential:5,commercial:9,industrial:13};
          for(const [zone,y] of Object.entries(zoneRows)){
            for(let i=0;i<9;i++){
              const x=4+i*3;
              app.core.paintZone([{x,y}],zone);
              buildings.push({
                id:`visual:${zone}:${i}`,lotId:`visual-lot:${zone}:${i}`,x,y,zone,
                definitionId:defs[zone][Math.floor(i/3)],status:'occupied',constructionStartedTick:0,completionTick:0
              });
            }
          }
          app.core.paintZone([{x:33,y:5}],'residential');
          buildings.push({
            id:'visual:construction',lotId:'visual-lot:construction',x:33,y:5,zone:'residential',
            definitionId:'residential_apartment',status:'construction',constructionStartedTick:0,completionTick:100
          });
          app.core.buildings.restore(buildings);

          for(const [type,x] of [['fire_station',5],['police_station',9],['clinic',13],['elementary_school',17],['landfill',21],['recycling_center',25]]){
            app.core.placeServiceFacility(type,x,17);
          }
          app.core.placeUtility('power',29,17);
          app.core.placeUtility('water',32,17);
          await app.renderer.preloadAssets();
          app.renderer.zoomBy(.72,500,360);
          await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
        }
        """)

        capture(page, "waterfront.png", 5, 4)
        capture(page, "suburban_edge.png", 6, 5)
        capture(page, "urban_mixed_density.png", 15, 7)
        capture(page, "dense_core.png", 26, 9)
        capture(page, "industrial_logistics.png", 20, 13)
        capture(page, "civic_cluster.png", 16, 17)
        capture(page, "construction.png", 33, 5)

        page.locator('[data-testid="traffic-overlay"]').select_option("volume")
        page.wait_for_timeout(80)
        capture(page, "traffic_freight.png", 25, 12)

        page.locator('[data-testid="traffic-overlay"]').select_option("none")
        page.locator('[data-testid="service-overlay"]').select_option("quality")
        page.wait_for_timeout(80)
        capture(page, "overlay.png", 16, 11)

        # Check loaded GPU frames as well as the on-disk atlas crops above.
        missing = page.evaluate("""async () => {
          const { PASS_A_ASSET_MANIFEST } = await import('http://civic.test/src/rendering/assets/PassAAssetManifest.js');
          const gpu = window.__civicApp.renderer.atlases;
          return [...gpu.diagnostics(), ...PASS_A_ASSET_MANIFEST.entries
            .filter(entry => !gpu.texture(entry.assetId)).map(entry => entry.assetId)];
        }""")
        assert not missing, missing
        center_on(page, 12, 10)
        assert page.evaluate("window.__civicApp.core.setIntersectionControl(12,10,'signal').ok")
        for tick, phase in [(0, "horizontal"), (30, "red"), (40, "vertical")]:
            page.evaluate("tick => window.__civicApp.core.clock.restore(tick, 0)", tick)
            page.wait_for_function("""phase => window.__civicApp.renderer.signals.some(
              s => s.node === 'n:12,10' && s.graphic.visible && s.phase === phase
                && s.graphic.context.instructions.length > 0)""", arg=phase)
        # Stage an engine one cell away, clear it, then reintroduce it mid-crossing.
        page.evaluate("""() => {
          const {core:c, renderer:r} = window.__civicApp;
          r.zoomBy(3,500,360);
          const trip = {id:"crossing", sourceTripId:"test", originBuildingId:"visual:commercial:2",
            destinationBuildingId:"visual:commercial:3", originRoadNodeId:"n:11,10",
            destinationRoadNodeId:"n:13,10", departureTick:30, travelerWeight:2, purpose:"commute"};
          c.mobility.tick({tick:30, roadGraph:c.transportationGraph, transit:c.transit,
            pathfinding:c.pathfinding, roadTravelTime:e=>e.freeFlowTicks, generateTrips:()=>[trip],
            submitCarTrip:()=>{}, travelerSegments:()=>[{key:"no-car", share:1,
              moneyWeightTicksPerCurrency:4, carAvailable:false, reducedMobility:false}]});
          const engine=c.serviceVehicles.listVehicles().find(v=>v.vehicleType==="fire_engine");
          const edge=c.transportationGraph.edges.find(e=>e.to==="n:12,10");
          if (!engine || !edge) throw Error("Missing crossing fixture");
          window.stageApproach = (tick, approaching) => {
            c.serviceVehicles.restore(approaching ? [{...engine, state:"outbound", edgeProgressTicks:0,
              edgeIds:[edge.id], currentEdgeIndex:0, currentNodeId:edge.from,
              destinationNodeId:edge.to, currentJobId:"service-job:1"}] : []);
            c.clock.restore(tick,0);
          };
        }""")
        center_on(page, 12, 10)
        for tick, approaching, status, braking in [
            (80, True, "waiting for traffic", False),
            (84, False, "crossing", False),
            (89, True, "crossing", True),
            (105, True, "moving", False),
        ]:
            page.evaluate("args => window.stageApproach(...args)", [tick, approaching])
            page.wait_for_function("""([status, braking]) => {
              const r = window.__civicApp.renderer;
              return r.streetJourneys().some(p=>p.trace.id==="crossing" && p.status===status)
                && (r.brakeLayer.context.instructions.length > 0) === braking;
            }""", arg=[status, braking])
        assert page.evaluate("window.__civicApp.core.setIntersectionControl(12,10,'stop').ok")
        page.wait_for_function("""() => !window.__civicApp.renderer.signals.some(
          s => s.node === 'n:12,10')""")
        browser.close()

    if errors:
        raise AssertionError("browser errors: " + repr(errors))
    expected = {
        "waterfront.png", "suburban_edge.png", "urban_mixed_density.png", "dense_core.png", "industrial_logistics.png",
        "civic_cluster.png", "construction.png", "traffic_freight.png", "overlay.png",
    }
    assert {p.name for p in OUTPUT.glob("*.png")} >= expected
    print("ISOMETRIC_VISUAL_SMOKE_PASS", {"output": str(OUTPUT), "scenes": len(expected)})


if __name__ == "__main__":
    main()
