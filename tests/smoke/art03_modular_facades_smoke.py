"""Exercise four authored building facades through live game selection and WebGL."""
import os
from io import BytesIO
from pathlib import Path
from urllib.parse import urlparse

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

from isometric_visual_smoke import DIST, assert_screenshot_has_variance, center_on, route_asset

ORIGIN = "http://civic.test"
FIXTURE = """async () => {
  const mod = path => import('http://civic.test/src/' + path + '.js');
  const {SimulationCore} = await mod('simulation/core/SimulationCore');
  const {TerrainGrid} = await mod('world/terrain/TerrainGrid');
  const {AssetRegistry} = await mod('rendering/assets/AssetRegistry');
  const {PASS_A_ASSET_MANIFEST} = await mod('rendering/assets/PassAAssetManifest');
  const {selectBuildingVariantEntry} = await mod('rendering/assets/VariantSelector');
  const {objectCommands} = await mod('rendering/passes/ObjectRenderPass');
  const {serializeCore} = await mod('save/save');
  const cells = Array.from({length: 24*24}, () => ({biome:'grass',elevation:.48,water:false,buildable:true}));
  const app = window.__civicApp;
  app.core = new SimulationCore({terrain: new TerrainGrid(24,24,cells), startingFunds:250000, seed:56427});
  const core = app.core; core.clock.setSpeed(0);
  const registry = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  const entries = registry.query({category:'building'});
  const slot = ({atlasId,sourceRect:r}) => atlasId==='buildings' ? r.y/192*32+r.x/128 : -1;
  const lookup = new Map(entries.map(e=>[e.assetId,slot(e)]));
  // Low-density shops have rendered sheets of their own.
  const specs = [['residential','residential_rowhouse',58,166],
    ['industrial','industrial_workshop',72,180]];
  const buildings=[];
  for(const [i,[zone,definitionId,...slots]] of specs.entries()){
    for(const [j,wanted] of slots.entries()){
      const x=8+i*3, y=10+j*3;
      let found;
      for(let n=0;n<10000;n++){
        const id='facade:'+wanted+':'+n;
        const b={id,lotId:'lot:'+id,x,y,zone,definitionId,status:'occupied',constructionStartedTick:0,completionTick:0};
        if(slot(selectBuildingVariantEntry(b,0,entries))===wanted){found=b;break;}
      }
      if(!found) throw Error('no stable building identity selects slot '+wanted);
      buildings.push(found); core.paintZone([{x,y}],zone);
    }
  }
  core.buildings.restore(buildings);
  const selected = turn => objectCommands(core,registry,turn).filter(c=>c.key.startsWith('building:'))
    .map(c=>lookup.get(c.assetId)).sort((a,b)=>a-b).join(',');
  for(let turn=0;turn<4;turn++) if(selected(turn)!=='58,72,166,180') throw Error('wrong facade selection');
  app.centerMap(); await app.renderer.preloadAssets();
  return JSON.stringify(serializeCore(core));
}"""


def render(browser, width, height, html, baseline=None):
    page = browser.new_page(viewport={"width": width, "height": height})
    faults = []
    page.on("pageerror", lambda error: faults.append(str(error)))

    def route(r, request):
        if baseline and urlparse(request.url).path.endswith("/assets/atlases/buildings.png"):
            r.fulfill(content_type="image/png", body=baseline.read_bytes())
        else:
            route_asset(r, request)

    try:
        page.route(ORIGIN+"/**", route)
        page.set_content(html, wait_until="domcontentloaded")
        page.get_by_test_id("start-city").click()
        page.wait_for_function("() => !!window.__civicApp")
        saved = page.evaluate(FIXTURE)
        page.wait_for_function("() => window.__civicApp.renderer.debugSceneStats().objectSprites === 4")
        center_on(page, 11, 11)
        page.wait_for_function("() => window.__civicApp.renderer.debugSceneStats().visibleObjectDrawables === 4")
        shot = page.locator("#world").screenshot()
        assert_screenshot_has_variance(shot, "facade fixture")
        assert page.evaluate("() => window.__civicApp.renderer.assetDiagnostics()") == []
        after = page.evaluate("""async () => {const {serializeCore}=await import('http://civic.test/src/save/save.js');
                       return JSON.stringify(serializeCore(window.__civicApp.core))}""")
        assert saved == after and not faults, faults
        return shot
    finally:
        page.close()


def main():
    html=(DIST/"index.html").read_text().replace("<head>", f'<head><base href="{ORIGIN}/">', 1)
    with sync_playwright() as p:
        browser=p.chromium.launch(executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"),headless=True,
            args=["--no-sandbox","--disable-dev-shm-usage","--use-gl=angle","--use-angle=swiftshader","--enable-unsafe-swiftshader"])
        for w,h in ((1600,1000),(1024,650)):
            live=render(browser,w,h,html)
            proof=os.environ.get("CIVIC_FACADE_PROOF")
            if proof: (Path(proof)/f"facades-after-{w}x{h}.png").write_bytes(live)
            if baseline := os.environ.get("CIVIC_FACADE_BASELINE_ATLAS"):
                old=render(browser,w,h,html,Path(baseline))
                if proof: (Path(proof)/f"facades-before-{w}x{h}.png").write_bytes(old)
                delta=ImageChops.difference(Image.open(BytesIO(old)).convert("RGB"),Image.open(BytesIO(live)).convert("RGB"))
                changed=delta.width*delta.height-delta.convert("RGB").point(lambda n: 255 if n else 0).convert("L").histogram()[0]
                assert changed>100,(w,h,changed)
                print("before/after visible pixels changed",changed)
            print("ART03_MODULAR_FACADES_SMOKE_PASS",w,h,"four actual retained sprites, four turn selectors, unchanged save")
        browser.close()


if __name__ == "__main__":
    main()
