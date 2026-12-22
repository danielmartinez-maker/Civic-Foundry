"""Verify the production Inspector reflects current road topology and saved cities."""
from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright

from env01_seasonal_heat_smoke import DIST, ORIGIN, serve_build


def main() -> None:
    html = (DIST / "index.html").read_text().replace(
        "<head>", f'<head><base href="{ORIGIN}/">', 1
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
            page.route(ORIGIN + "/**", serve_build)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            page.evaluate("""async () => {
              const [{SimulationCore}, {TerrainGrid}] = await Promise.all([
                import('http://civic.test/src/simulation/core/SimulationCore.js'),
                import('http://civic.test/src/world/terrain/TerrainGrid.js'),
              ]);
              const app = window.__civicApp;
              const terrain = new TerrainGrid(28, 16, Array.from({length: 28*16},
                () => ({elevation: .5, water: false, buildable: true, biome: 'grass'})));
              const core = app.core = new SimulationCore({terrain, seed: 17, startingFunds: 500000});
              if (!core.buildRoad(Array.from({length: 9}, (_, i) => ({x:14, y:i+4})), 'local').ok) {
                throw Error('road corridor fixture');
              }
              app.tools.setTool('inspect');
            }""")

            def inspect_green():
                point = page.evaluate("""async () => {
                  const app = window.__civicApp;
                  app.focusMapCell(13, 8);
                  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
                  const rect = document.querySelector('#world').getBoundingClientRect();
                  const hit = app.renderer.worldToCanvas(13, 8, app.core);
                  return {x:rect.left + hit.x, y:rect.top + hit.y};
                }""")
                assert page.evaluate(
                    "p => document.elementFromPoint(p.x, p.y)?.id === 'world'", point
                ), point
                page.mouse.click(**point)
                return page.locator("#inspector-content")

            inspector = inspect_green()
            expect(inspector).to_contain_text("72 of 81 local tiles · 2 patches")
            expect(inspector).to_contain_text("Possible single-tile links: 9 (9 road, 0 building)")
            assert page.evaluate("window.__civicApp.core.bulldozeAt(14, 8).ok")
            inspector = inspect_green()
            expect(inspector).to_contain_text("73 of 81 local tiles · 1 patch")
            expect(inspector).to_contain_text("No single-tile road or building link")
            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            expect(inspect_green()).to_contain_text("73 of 81 local tiles · 1 patch")
            print("ENV04_GREEN_CORRIDOR_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
