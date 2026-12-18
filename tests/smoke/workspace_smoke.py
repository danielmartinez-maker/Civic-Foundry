"""Run after npm run build with the existing browser smoke dependencies."""
import os
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright
from phase6_smoke import route_asset


def main():
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=os.getenv("CIVIC_FOUNDRY_CHROMIUM"))
        page = browser.new_page(viewport={"width": 1366, "height": 768})
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)) or print(error))
        page.route("http://civic.test/**", route_asset)
        page.goto("http://civic.test/")
        page.wait_for_function("() => !!window.__civicApp")
        page.set_default_timeout(12000)
        page.get_by_test_id("speed-0").click()
        capture = Path(tempfile.gettempdir()) / "city-workspace.png"
        page.mouse.move(450, 300)
        page.locator("#world").focus()
        page.screenshot(path=capture)
        layers = page.get_by_role("button", name="Map layers", exact=True)
        assert layers.is_visible(), "Missing map layer disclosure"
        page.get_by_test_id("traffic-overlay").select_option("speed")
        layers.click()
        assert not page.get_by_test_id("traffic-overlay").is_visible()
        page.get_by_role("button", name="Clear layer").click()
        assert page.get_by_test_id("traffic-overlay").input_value() == "none"
        page.get_by_role("button", name="Inspector", exact=True).click()
        assert not page.locator("#inspector-content").is_visible()
        page.get_by_test_id("tool-road-local").click()
        assert page.locator("[data-tool-name]").inner_text().lower() == "local road"
        page.get_by_role("button", name="Zones", exact=True).click()
        assert not page.get_by_test_id("tool-road-local").is_visible()
        page.get_by_test_id("tool-zone-commercial").click()
        page.locator("#world").focus()
        page.keyboard.press("r")
        assert page.get_by_test_id("tool-road-local").get_attribute("aria-pressed") == "true"
        assert page.get_by_test_id("tool-road-local").is_visible()
        page.get_by_role("button", name="All tools").click()
        layers.click()
        for select in page.locator("#layer-options select").all():
            select.select_option(index=1)
            page.get_by_role("button", name="Clear layer").click()
            assert select.input_value() == "none"
        for width, height in [(1366, 768), (1024, 640), (800, 600)]:
            page.set_viewport_size({"width": width, "height": height})
            page.get_by_test_id("tab-budget").click()
            assert page.locator("#dock-budget").is_visible()
            page.get_by_role("button", name="Close panel").click()
            assert not page.locator("#dock-budget").is_visible()
            page.get_by_test_id("tool-inspect").click()
            assert page.locator("#inspector-content").is_visible()
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        assert not errors, errors
        browser.close()
        print("Workspace smoke passed")


if __name__ == "__main__":
    main()
