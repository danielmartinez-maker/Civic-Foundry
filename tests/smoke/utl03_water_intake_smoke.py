"""Play the mapped intake slice in the ordinary starter city."""
from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright

from utl06_water_backup_smoke import ORIGIN, route_asset


def main() -> None:
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"),
            headless=True,
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            errors: list[str] = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", route_asset)
            page.goto(ORIGIN + "/index.html", wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            page.get_by_test_id("speed-0").click()
            page.get_by_test_id("tool-water").click()
            hit = page.evaluate("""() => {
              const { core, renderer } = window.__civicApp;
              const point = renderer.worldToCanvas(49, 35, core);
              const canvas = document.querySelector("#world").getBoundingClientRect();
              return { x: canvas.left + point.x, y: canvas.top + point.y };
            }""")
            page.mouse.click(hit["x"], hit["y"])
            expect(page.locator("#notification")).to_contain_text("Water works placed.")
            page.evaluate("() => window.__civicApp.core.step(10)")
            page.get_by_test_id("tab-city").click()
            output = page.locator('[data-hud="water-source-output"]')
            sources = page.locator('[data-hud="water-source-count"]')
            expect(output).to_have_text("119 / 150 units")
            expect(sources).to_have_text("1 mapped · 0 legacy-rated · 0 offline")
            page.get_by_test_id("tool-inspect").click()
            hit = page.evaluate("""async () => {
              const app = window.__civicApp;
              app.focusMapCell(49, 35);
              await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
              const point = app.renderer.worldToCanvas(49, 35, app.core);
              const canvas = document.querySelector("#world").getBoundingClientRect();
              return [canvas.left + point.x, canvas.top + point.y];
            }""")
            page.mouse.click(*hit)
            detail = page.locator("#inspector-content")
            expect(detail).to_contain_text("intake at tick")
            expect(detail).to_contain_text("1 connected pump")
            expect(detail).to_contain_text("This pump produced 119 units")
            assert not errors, errors
            print("UTL03_WATER_INTAKE_SMOKE_PASS", width, height)
            page.close()
        browser.close()


if __name__ == "__main__":
    main()
