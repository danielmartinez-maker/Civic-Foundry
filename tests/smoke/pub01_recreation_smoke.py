"""Render pocket recreation on the starter and verify GPU zoning invalidation."""
from __future__ import annotations

import os
from pathlib import Path

from playwright.sync_api import sync_playwright

from isometric_visual_smoke import DIST, center_on, route_asset

ORIGIN = 'http://civic.test'
COLLECT = """async () => {
  const { objectCommands } = await import('http://civic.test/src/rendering/passes/ObjectRenderPass.js');
  const { AssetRegistry } = await import('http://civic.test/src/rendering/assets/AssetRegistry.js');
  const { PASS_A_ASSET_MANIFEST } = await import('http://civic.test/src/rendering/assets/PassAAssetManifest.js');
  const app = window.__civicApp;
  const registry = new AssetRegistry(PASS_A_ASSET_MANIFEST);
  const entries = new Map(registry.query({category:'recreation'}).map(entry => [entry.assetId,entry.subcategory]));
  await app.renderer.preloadAssets();
  return objectCommands(app.core,registry,0).filter(c => c.key.startsWith('recreation:'))
    .map(c => ({key:c.key,x:c.x,y:c.y,family:entries.get(c.assetId)}));
}"""
FAMILIES = {'playground', 'picnic', 'court', 'fitness', 'bike-parking', 'trailhead', 'pocket-park', 'dog-run'}


def main():
    html = (DIST / 'index.html').read_text().replace('<head>', f'<head><base href="{ORIGIN}/">', 1)
    with sync_playwright() as p:
        browser = p.chromium.launch(
            executable_path=os.environ.get('CIVIC_FOUNDRY_CHROMIUM'),
            headless=True, args=['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=angle',
                                '--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={'width': width, 'height': height})
            errors = []
            page.on('pageerror', lambda error: errors.append(str(error)))
            page.route(ORIGIN + '/**', route_asset)
            page.set_content(html, wait_until='domcontentloaded')
            page.get_by_test_id("start-city").click()
            page.wait_for_function('() => !!window.__civicApp')
            page.evaluate('() => window.__civicApp.core.clock.setSpeed(0)')
            starter = page.evaluate(COLLECT)
            assert starter and len({c['family'] for c in starter}) >= 4, starter
            page.wait_for_function('key => !!window.__civicApp.renderer.objectSprites?.sprite(key)', arg=starter[0]['key'])

            page.evaluate("""async () => {
              const { SimulationCore } = await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const { TerrainGrid } = await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const app = window.__civicApp;
              const w=72,h=25;
              const cells=Array.from({length:w*h},()=>({elevation:.5,water:false,buildable:true,biome:'grass'}));
              app.core=new SimulationCore({terrain:new TerrainGrid(w,h,cells),startingFunds:1000000});
              app.core.clock.setSpeed(0);
              for(const y of [4,8,12,16]) app.core.buildRoad(Array.from({length:66},(_,i)=>({x:i+3,y})), 'local');
              app.centerMap();
            }""")
            scenery = page.evaluate(COLLECT)
            assert {entry['family'] for entry in scenery} == FAMILIES, scenery
            page.wait_for_function(
                'keys => keys.every(key => !!window.__civicApp.renderer.objectSprites?.sprite(key))',
                arg=[c['key'] for c in scenery],
            )
            bike = next(c for c in scenery if c['family'] == 'bike-parking' and 8 < c['x'] < 62)
            center_on(page, bike['x'], bike['y'])
            page.wait_for_function("() => document.querySelector('#world').getBoundingClientRect().width > 0")
            proof = os.environ.get('CIVIC_RECREATION_PROOF')
            if proof:
                page.evaluate('() => new Promise(ok => requestAnimationFrame(() => requestAnimationFrame(ok)))')
                page.screenshot(path=str(Path(proof) / f'gameplay_{width}.png'))
            # Zoning alone must invalidate retained scenery. Road/building
            # revisions remain unchanged during this check.
            assert page.evaluate("""({x,y}) => {
              const a=window.__civicApp;
              return a.core.paintZone([{x,y}],'residential').painted;
            }""", bike) == 1
            page.wait_for_function('key => !window.__civicApp.renderer.objectSprites.sprite(key)', arg=bike['key'])
            assert not page.evaluate('() => window.__civicApp.renderer.assetDiagnostics()'), errors
            assert not errors, errors
            print('PUB01_RECREATION_SMOKE_PASS', width, height, len(starter), len(scenery), sorted(FAMILIES))
            page.close()
        browser.close()


if __name__ == '__main__':
    main()
