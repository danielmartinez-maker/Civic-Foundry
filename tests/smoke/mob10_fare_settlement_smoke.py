from __future__ import annotations

import mimetypes
import os
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import expect, sync_playwright

DIST = Path(__file__).resolve().parents[2] / "dist"
ORIGIN = "http://civic.test"


def route_asset(route):
    path = (DIST / urlparse(route.request.url).path.lstrip("/")).resolve()
    if DIST not in path.parents or not path.is_file():
        route.abort()
        return
    route.fulfill(
        status=200, body=path.read_bytes(),
        content_type=mimetypes.guess_type(path.name)[0] or "application/octet-stream",
    )


def main() -> None:
    html = (DIST / "index.html").read_text().replace(
        "<head>", f'<head><base href="{ORIGIN}/">', 1,
    )
    errors: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            executable_path=os.environ.get("CIVIC_FOUNDRY_CHROMIUM"), headless=True,
            args=["--no-sandbox", "--disable-dev-shm-usage"],
        )
        for width, height in [(1600, 1000), (1024, 650)]:
            page = browser.new_page(viewport={"width": width, "height": height})
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.route(ORIGIN + "/**", route_asset)
            page.set_content(html, wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            page.evaluate("() => window.__civicApp.core.clock.setSpeed(0)")
            page.get_by_test_id("tab-transit").click()
            status = page.get_by_test_id("transit-fare-settlement")
            expect(status).to_have_text("No snapshot sampled yet.")
            page.get_by_role("button", name="Check fare settlement").press("Enter")
            expect(status).to_contain_text("Pending next credit: $0.00")
            expect(status).to_contain_text("Visible fare credits match the settlement cursor.")
            page.evaluate("""() => {
              const t = window.__civicApp.core.treasury;
              t.credit(50, 'Transit fare revenue');
            }""")
            page.get_by_role("button", name="Check fare settlement").press("Enter")
            expect(status).to_contain_text("Visible Treasury fare credits: $50.00")
            expect(status).to_contain_text("Older attribution cannot be established")
            page.evaluate("""() => {
              const t = window.__civicApp.core.treasury;
              for (let i=0;i<129;i++) t.credit(1,'Fixture unrelated receipt');
            }""")
            page.get_by_role("button", name="Check fare settlement").press("Enter")
            expect(status).to_contain_text("earlier cash credits are outside this view")
            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            expect(status).to_have_text("No snapshot sampled yet.")
            page.get_by_role("button", name="Check fare settlement").press("Enter")
            expect(status).to_contain_text("earlier cash credits are outside this view")
            print("MOB10_FARE_SETTLEMENT_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
