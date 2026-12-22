"""Verify sampled unemployment history through the player-facing Economy drawer."""
from __future__ import annotations

import os
from playwright.sync_api import expect, sync_playwright
from env01_seasonal_heat_smoke import ORIGIN, serve_build


def main() -> None:
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.getenv("CIVIC_FOUNDRY_CHROMIUM"),
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in ((1600, 1000), (1024, 650)):
            page = browser.new_page(viewport={"width": width, "height": height})
            page.route(ORIGIN + "/**", serve_build)
            page.goto(f"{ORIGIN}/index.html", wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            page.evaluate("""() => {
                const core = window.__civicApp.core;
                core.clock.setSpeed(0);
                core.step(201);
            }""")
            page.get_by_test_id("tab-economy").click()
            panel = page.get_by_test_id("economy-panel")
            expect(panel).to_contain_text("Estimated unemployment duration")
            expect(panel).to_contain_text("aggregate counts, not individual spells")
            output = panel.inner_text().split("Estimated unemployment duration")[1].splitlines()[1]
            page.evaluate("() => window.__civicApp.save()")
            expect(page.locator("#notification")).to_contain_text("City saved")
            page.evaluate("() => window.__civicApp.load()")
            expect(page.locator("#notification")).to_contain_text("City loaded")
            expect(panel).to_contain_text(output)
            print("ECO05_DURATION_SMOKE_PASS", width, height)
            page.close()
        browser.close()


if __name__ == "__main__":
    main()
