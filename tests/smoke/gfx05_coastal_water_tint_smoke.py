"""Confirm retained GPU water particles receive bands across a chunk boundary."""
import os

from playwright.sync_api import sync_playwright

from env01_seasonal_heat_smoke import ORIGIN, serve_build


def main():
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.getenv("CIVIC_FOUNDRY_CHROMIUM"),
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", serve_build)
            page.goto(ORIGIN + "/index.html")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            result = page.evaluate("""async () => {
              const app = window.__civicApp;
              const {SimulationCore} = await import('/src/simulation/core/SimulationCore.js');
              const {TerrainGrid} = await import('/src/world/terrain/TerrainGrid.js');
              const size = {width: 40, height: 24};
              const cells = Array.from({length: 960}, (_, i) => {
                const water = i % 40 >= 15;
                return { elevation: water ? .25 : .5, water, buildable: !water, biome: water ? 'water' : 'grass' };
              });
              app.core = new SimulationCore({terrain: new TerrainGrid(40, 24, cells), seed: 4242});
              app.core.clock.setSpeed(0);
              const renderer = app.renderer;
              app.centerMap();
              await renderer.preloadAssets();
              const settle = () => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(r))));
              const colors = () => {
                const particles = Array.from(renderer.terrainChunks.values()).flatMap(c => c.tiles.particleChildren);
                return [15, 16, 17, 39].map(x => {
                  const point = renderer.camera.worldToLogical(x, 12, size);
                  const particle = particles.find(p => p.x === point.x && p.y === point.y);
                  if (!particle) throw Error('missing retained terrain particle at ' + x);
                  return particle.tint;
                });
              };
              await settle();
              const before = renderer.debugSceneStats(), initial = colors();
              await settle();
              const idle = renderer.debugSceneStats();
              renderer.rotate(1);
              await settle();
              return {before, idle, initial, rotated: colors(), last: renderer.debugSceneStats()};
            }""")
            bands = result["initial"]
            assert (bands[0] >> 16) > (bands[1] >> 16) > (bands[2] >> 16), result
            assert bands[2] == bands[3], result
            assert result["rotated"] == bands, result
            for key in ["terrainSprites", "terrainChunks"]:
                assert result["before"][key] == result["last"][key] > 0, result
            for key in ["terrainRebuilds", "renderedFrames"]:
                assert result["before"][key] == result["idle"][key], result
            assert not errors, errors
            print("GFX05_COASTAL_TINT_PASS", width, height, bands)
            page.close()
        browser.close()


if __name__ == "__main__":
    main()
