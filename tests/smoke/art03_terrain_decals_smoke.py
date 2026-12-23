"""Prove the host actually draws the new terrain atlas through the game renderer."""
from __future__ import annotations

import os
from pathlib import Path

from playwright.sync_api import sync_playwright

from isometric_visual_smoke import DIST, assert_screenshot_has_variance, center_on, route_asset

ORIGIN = 'http://civic.test'
# Rock is still on the terrain sheet. Grass and forest have their own.
EXPECTED_SLOTS = {f'terrain:{style * 8 + i}' for style in (2, 5, 8) for i in (4, 5)} | {f'ground:{i}' for i in range(40)}


def main():
    html = (DIST / 'index.html').read_text().replace('<head>', f'<head><base href="{ORIGIN}/">', 1)
    with sync_playwright() as p:
        browser = p.chromium.launch(
            executable_path=os.environ.get('CIVIC_FOUNDRY_CHROMIUM'), headless=True,
            args=['--no-sandbox', '--disable-dev-shm-usage', '--use-gl=angle',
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
            result = page.evaluate("""async () => {
              const { SimulationCore } = await import('http://civic.test/src/simulation/core/SimulationCore.js');
              const { TerrainGrid } = await import('http://civic.test/src/world/terrain/TerrainGrid.js');
              const { terrainCommands } = await import('http://civic.test/src/rendering/passes/GroundRenderPass.js');
              const { AssetRegistry } = await import('http://civic.test/src/rendering/assets/AssetRegistry.js');
              const { PASS_A_ASSET_MANIFEST } = await import('http://civic.test/src/rendering/assets/PassAAssetManifest.js');
              const { serializeCore } = await import('http://civic.test/src/save/save.js');
              const w = 40, h = 24;
              const cells = Array.from({length: w*h}, (_, i) => {
                const x = i % w;
                const biome = ['grass','forest','rock','water'][Math.floor(x/10)];
                return { biome, elevation: biome === 'water' ? .2 : .48,
                         water: biome === 'water', buildable: biome !== 'water' };
              });
              const app = window.__civicApp;
              app.core = new SimulationCore({terrain: new TerrainGrid(w, h, cells), startingFunds: 250000, seed: 20238});
              app.core.clock.setSpeed(0);
              app.core.buildRoad(Array.from({length: 9},(_, i)=>({x: i+1, y: 11})), 'local');
              app.centerMap();
              await app.renderer.preloadAssets();
              const registry = new AssetRegistry(PASS_A_ASSET_MANIFEST);
              const slots = new Map(registry.query({category: 'terrain'}).map(
                ({assetId, atlasId, sourceRect: r}) => [assetId,
                  `${atlasId}:${(r.y / r.height) * (atlasId === 'ground' ? 20 : 8) + r.x / r.width}`]));
              const commands = turn => terrainCommands(app.core, registry, turn);
              const initial = commands(0);
              const identities = order => JSON.stringify(order.map(c => [c.key, c.assetId].join('|')).sort());
              return {
                slots: [...new Set(initial.map(c => slots.get(c.assetId)))],
                stable: [1,2,3].every(turn => identities(commands(turn)) === identities(initial)),
                serialized: JSON.stringify(serializeCore(app.core)),
              };
            }""")
            assert set(result['slots']) >= EXPECTED_SLOTS
            assert result['stable']
            page.wait_for_function('() => window.__civicApp.renderer.debugSceneStats().terrainSprites === 960')
            canvas = page.locator('#world')
            for turn, zoom in [(0, 1), (1, 1.4)]:
                page.evaluate("""([turn,zoom]) => {
                  const app = window.__civicApp, r = app.renderer;
                  if (turn) r.rotate(1);
                  const rect = document.querySelector('#world').getBoundingClientRect();
                  r.zoomBy(zoom, rect.width*.5, rect.height*.5);
                }""", [turn, zoom])
                center_on(page, 18, 11)
                png = canvas.screenshot(type='png')
                assert_screenshot_has_variance(png, f'{width}x{height} quarter-turn {turn}')
                if proof := os.environ.get('CIVIC_TERRAIN_PROOF'):
                    (Path(proof) / f'terrain-{width}x{height}-{turn}.png').write_bytes(png)
            after = page.evaluate("""async () => {
              const { serializeCore } = await import('http://civic.test/src/save/save.js');
              return JSON.stringify(serializeCore(window.__civicApp.core));
            }""")
            assert after == result['serialized'], 'terrain drawing or rotation changed the save'
            assert page.evaluate('() => window.__civicApp.renderer.assetDiagnostics()') == []
            assert not errors, errors
            print('ART03_TERRAIN_DECALS_SMOKE_PASS', width, height, '46 slots; 960 terrain sprites; no save changes')
            page.close()
        browser.close()


if __name__ == '__main__':
    main()
