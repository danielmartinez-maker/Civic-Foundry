"""Run after npm run build:typescript with the existing browser smoke dependencies."""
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
        menu = page.get_by_role("dialog", name="Civic Foundry")
        assert menu.is_visible(), "First launch needs a main menu"
        assert page.evaluate("window.__civicApp.core.clock.tick") == 0
        assert menu.get_by_role("button", name="Load saved city").is_disabled()
        page.keyboard.press("Enter")
        guide = page.get_by_role("region", name="First city tutorial")
        assert guide.is_visible()
        assert page.evaluate("window.__civicApp.core.clock.speed") == 0
        assert "1 of" in guide.inner_text()
        guide.get_by_role("button", name="Next").click()
        assert "2 of" in guide.inner_text()
        guide.get_by_role("button", name="Back").click()
        assert "1 of" in guide.inner_text()
        def click_cell(x, y):
            point = page.evaluate("""([x,y]) => {
                const {renderer, core} = window.__civicApp;
                const rect = renderer.canvas.getBoundingClientRect();
                const tile = renderer.tilePolygon(x,y,core);
                return [rect.left + tile.reduce((sum,p) => sum+p.x,0)/tile.length,
                        rect.top + tile.reduce((sum,p) => sum+p.y,0)/tile.length];
            }""", [x, y])
            page.mouse.click(*point)

        click_cell(58, 35)
        assert "2 of" in guide.inner_text()
        guide.get_by_role("button", name="Select Residential zone").click()
        click_cell(56, 36)
        assert "2 of" in guide.inner_text(), "Rejected zoning must not advance"
        click_cell(58, 35)
        assert "3 of" in guide.inner_text()
        guide.get_by_role("button", name="Select Power plant").click()
        click_cell(59, 35)
        assert "4 of" in guide.inner_text()
        guide.get_by_role("button", name="Select Water works").click()
        click_cell(60, 35)
        assert "5 of" in guide.inner_text()
        guide.get_by_role("button", name="Play at 1").click()
        assert "6 of" in guide.inner_text()
        page.get_by_test_id("speed-0").click()
        tick = page.evaluate("window.__civicApp.core.clock.tick")
        guide.get_by_role("button", name="End tutorial").click()
        assert not guide.is_visible()
        page.get_by_role("button", name="Menu", exact=True).click()
        assert menu.is_visible()
        page.keyboard.press("Escape")
        assert not menu.is_visible()
        assert page.evaluate("window.__civicApp.core.clock.tick") == tick
        page.get_by_role("button", name="All tools").click()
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
        page.get_by_test_id("tab-budget").click()
        page.get_by_role("button", name="Menu", exact=True).click()
        menu.get_by_role("button", name="Start tutorial").click()
        assert guide.is_visible(), "The open drawer must not hide a restarted lesson"
        assert guide.evaluate("el => el.scrollWidth <= el.clientWidth")
        guide.get_by_role("button", name="End tutorial").click()
        page.get_by_test_id("save").click()
        page.wait_for_function("window.__civicApp.hasSavedCity()")
        page.reload()
        menu.get_by_role("button", name="Load saved city").click()
        page.wait_for_function("window.__civicApp.core.zoning.list().length > 0")
        assert not menu.is_visible()
        page.set_viewport_size({"width": 1366, "height": 768})
        page.get_by_role("button", name="Menu", exact=True).click()
        bus = menu.get_by_role("button", name="Plan a bus route")
        assert bus.is_visible(), "The menu should offer a bus lesson"
        bus.click()
        coach = page.get_by_role("region", name="City guide")
        coach.get_by_role("button", name="Select Transit stop").click()
        click_cell(56, 36)
        assert "0 of 2" in coach.inner_text()
        click_cell(53, 35)
        assert "1 of 2" in coach.inner_text()
        click_cell(62, 35)
        coach.get_by_role("button", name="Show line controls").click()
        page.get_by_test_id("create-transit-line").click()
        coach.get_by_role("button", name="Show route controls").click()
        page.get_by_test_id("set-transit-route").click()
        coach.get_by_role("button", name="Show service settings").click()
        page.get_by_test_id("transit-fleet").fill("2")
        page.get_by_test_id("transit-enabled").check()
        page.get_by_test_id("apply-transit-config").click()
        assert "Service enabled" in coach.inner_text()
        coach.get_by_role("button", name="End guide").click()
        assert not coach.is_visible()
        page.get_by_role("button", name="Plan a bus route").click()
        assert "Service enabled" in coach.inner_text()
        coach.get_by_role("button", name="Show operations").click()
        assert page.get_by_test_id("transit-operations-panel").evaluate("el => el === document.activeElement")
        page.get_by_test_id("tab-city").click()
        assert not coach.is_visible(), "Switching topics should restore the Inspector"
        assert page.locator(".sidecar").is_visible()
        page.set_viewport_size({"width": 800, "height": 600})
        page.get_by_test_id("tab-budget").click()
        before = page.evaluate("window.__civicApp.core.taxes.getRates()")
        page.get_by_role("button", name="Try a tax comparison").click()
        assert coach.is_visible()
        assert coach.evaluate("el => el.scrollWidth <= el.clientWidth")
        page.get_by_label("Residential draft rate").fill("12")
        page.get_by_role("button", name="Compare rates", exact=True).click()
        assert "Review the comparison" in coach.inner_text()
        coach.get_by_role("button", name="Show results").click()
        assert page.get_by_test_id("tax-scenario-summary").is_visible()
        page.get_by_role("button", name="Reset draft", exact=True).click()
        assert "Review the comparison" not in coach.inner_text()
        assert page.evaluate("window.__civicApp.core.taxes.getRates()") == before
        page.reload()
        living = menu.get_by_role("button", name="Play populated city")
        assert living.is_visible(), "A populated start should be available at launch"
        saved = page.evaluate("JSON.stringify(localStorage)")
        living.click()
        page.get_by_test_id("speed-0").click()
        assert page.evaluate("JSON.stringify(localStorage)") == saved
        assert page.evaluate("window.__civicApp.core.traffic.activeVehicles.length > 0")
        for mode in ["car", "walk", "cycle", "bus"]:
            page.get_by_test_id("tab-city").click()
            find = page.get_by_test_id("find-" + mode)
            assert find.is_enabled(), mode
            find.click()
            assert page.evaluate("window.__civicApp.selectedMapCell() !== null")
            if mode in ("walk", "cycle"):
                assert page.get_by_label("Track walking or cycling journey").input_value().endswith("/" + mode)
        page.get_by_role("button", name="Menu", exact=True).click()
        assert not living.is_visible(), "Resuming a city must not offer a one-click reset"
        assert not errors, errors
        browser.close()
        print("Workspace smoke passed")


if __name__ == "__main__":
    main()
