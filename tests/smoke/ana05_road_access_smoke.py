from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright

from trn02_turn_restrictions_smoke import DIST, ORIGIN, route_asset


def main() -> None:
    html = (DIST / "index.html").read_text().replace("<head>", f'<head><base href="{ORIGIN}/">', 1)
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"), args=["--no-sandbox"])
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.route(ORIGIN + "/**", route_asset)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            page.evaluate("() => window.__civicApp.core.clock.setSpeed(0)")
            page.get_by_test_id("tab-city").click()
            button = page.get_by_role("button", name="Check road access")
            button.focus()
            page.keyboard.press("Enter")
            panel = page.get_by_test_id("road-access-audit")
            expect(panel.get_by_role("status")).to_contain_text("live regional road connections")
            expect(panel).to_contain_text("Physical connectivity only")
            expect(button).to_be_focused()
            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            expect(panel.get_by_role("status")).to_have_count(0)
            print("ANA05_ROAD_ACCESS_SMOKE_PASS", width, height)
            page.close()
        browser.close()


if __name__ == "__main__":
    main()
