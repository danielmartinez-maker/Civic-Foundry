"""Show a building from each rendered sheet of large ones. Sheets load once, when they are needed."""
import os
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import sync_playwright

from isometric_visual_smoke import DIST, assert_screenshot_has_variance, center_on, route_asset

ORIGIN = "http://civic.test"
SHEETS = ["factories", "midrise", "offices", "public", "sites", "towers", "workshops"]
FIXTURE = """async () => {
  const mod = path => import('http://civic.test/src/' + path + '.js');
  const {SimulationCore} = await mod('simulation/core/SimulationCore');
  const {TerrainGrid} = await mod('world/terrain/TerrainGrid');
  const {AssetRegistry} = await mod('rendering/assets/AssetRegistry');
  const {PASS_A_ASSET_MANIFEST} = await mod('rendering/assets/PassAAssetManifest');
  const {objectCommands, lotCommands, shadowCommands} = await mod('rendering/passes/ObjectRenderPass');
  const {serializeCore} = await mod('save/save');
  const cells = Array.from({length: 24*24}, () => ({biome:'grass',elevation:.48,water:false,buildable:true}));
  const app = window.__civicApp;
  app.core = new SimulationCore({terrain: new TerrainGrid(24,24,cells), startingFunds:5000000, seed:56427});
  const core = app.core; core.clock.setSpeed(0);
  core.buildRoad(Array.from({length: 12}, (_, i) => ({x: 6 + i, y: 12})), 'local');
  const specs = [
    ['residential','residential_rowhouse','occupied'], ['residential','residential_apartment','occupied'],
    ['commercial','commercial_office','occupied'], ['industrial','industrial_workshop','occupied'],
    ['industrial','industrial_plant','occupied'], ['residential','residential_apartment','construction']];
  const buildings = specs.map(([zone,definitionId,status], i) => {
    // Some are north of the road and some are south of it.
    const x = 7 + i, y = i % 2 ? 11 : 13, id = 'large:' + i;
    core.paintZone([{x,y}], zone);
    return {id,lotId:'lot:'+id,x,y,zone,definitionId,status,constructionStartedTick:-80,completionTick:20};
  });
  core.buildings.restore(buildings);
  const placed = core.placeUtility?.('water', 14, 11);
  if (placed && placed.ok === false) throw Error('no water plant: ' + JSON.stringify(placed));
  const registry = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  const sheets = new Set();
  for (let turn = 0; turn < 4; turn++) {
    const shown = objectCommands(core, registry, turn).filter(it => /^(building|utility):/.test(it.key));
    if (shown.length !== 7) throw Error('objects are missing: ' + shown.length);
    if (lotCommands(shown, registry).length !== 7) throw Error('a yard is missing');
    if (shadowCommands(shown, registry).length !== 7) throw Error('a shadow is missing');
    for (const {assetId, y} of shown) {
      const {atlasId, orientation} = registry.entry(assetId);
      sheets.add(atlasId);
      // Their front stays at the road.
      const front = ((y === 11 ? 0 : 2) + turn) % 4;
      if (atlasId !== 'sites' && orientation !== front) throw Error(assetId + ' looks away from the road');
    }
  }
  app.centerMap();
  return {sheets: [...sheets].sort(), saved: JSON.stringify(serializeCore(core))};
}"""


def show(browser, width, height, html):
    page = browser.new_page(viewport={"width": width, "height": height})
    faults, loaded = [], []
    page.on("request", lambda request: loaded.append(Path(urlparse(request.url).path).stem)
            if "/assets/atlases/" in request.url else None)
    page.on("pageerror", lambda error: faults.append(str(error)))
    try:
        page.route(ORIGIN + "/**", route_asset)
        page.set_content(html, wait_until="domcontentloaded")
        page.get_by_test_id("start-city").click()
        page.wait_for_function("() => !!window.__civicApp")
        page.wait_for_function("() => window.__civicApp.renderer.debugSceneStats().atlasGeneration > 0")
        assert "terrain" in loaded and not set(SHEETS) & set(loaded), loaded
        result = page.evaluate(FIXTURE)
        assert result["sheets"] == SHEETS, result["sheets"]
        center_on(page, 10, 12)
        page.wait_for_function("() => window.__civicApp.renderer.debugSceneStats().visibleObjectDrawables >= 7")
        page.wait_for_function("() => window.__civicApp.renderer.debugSceneStats().objectSprites >= 7")
        assert set(SHEETS) <= set(loaded) and "shops" not in loaded, loaded
        assert len(loaded) == len(set(loaded)), loaded
        assert_screenshot_has_variance(page.locator("#world").screenshot(), "large buildings")
        assert page.evaluate("() => window.__civicApp.renderer.assetDiagnostics()") == []
        after = page.evaluate("""async () => {const {serializeCore}=await import('http://civic.test/src/save/save.js');
                       return JSON.stringify(serializeCore(window.__civicApp.core))}""")
        assert result["saved"] == after and not faults, faults
    finally:
        page.close()


def main():
    html = (DIST / "index.html").read_text().replace("<head>", f'<head><base href="{ORIGIN}/">', 1)
    with sync_playwright() as p:
        browser = p.chromium.launch(executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"), headless=True,
            args=["--no-sandbox", "--disable-dev-shm-usage", "--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"])
        for width, height in ((1600, 1000), (1024, 650)):
            show(browser, width, height, html)
            print("ART01_LARGE_BUILDINGS_SMOKE_PASS", width, height, "seven sheets, four turns, unchanged save")
        browser.close()


if __name__ == "__main__":
    main()
