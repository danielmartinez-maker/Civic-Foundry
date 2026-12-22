"""Exercise the tax draft and actual policy via the built Budget UI."""
from __future__ import annotations

import os

from playwright.sync_api import expect, sync_playwright

from env01_seasonal_heat_smoke import ORIGIN, serve_build


def main() -> None:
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
            page.goto(f"{ORIGIN}/index.html", wait_until="domcontentloaded")
            page.get_by_test_id("start-city").click()
            page.wait_for_function("() => !!window.__civicApp")
            prior = page.evaluate("""() => {
                const c=window.__civicApp.core; c.clock.setSpeed(0); c.step(50);
                return [c.treasury.balance, c.taxes.getRates(), c.taxRevenue];
            }""")
            page.get_by_test_id("tab-budget").click()
            page.get_by_text("Compare tax rates before applying", exact=True).click()
            apply = page.get_by_role("button", name="Apply all rates")
            compare = page.get_by_role("button", name="Compare rates")
            compare.press("Enter")
            expect(apply).to_be_enabled()
            page.get_by_test_id("tab-budget").click()
            page.get_by_test_id("tab-budget").click()
            expect(apply).to_be_disabled()
            page.get_by_label("Residential draft rate").fill("0")
            page.get_by_label("Commercial draft rate").fill("25")
            industrial = page.get_by_label("Industrial draft rate")
            industrial.fill("")
            compare.press("Enter")
            expect(apply).to_be_disabled()
            industrial.fill("12.5")
            compare.press("Enter")
            expect(apply).to_be_enabled()
            expect(page.get_by_test_id("tax-scenario-summary")).to_contain_text("Draft assessment")
            assert page.evaluate("() => [window.__civicApp.core.treasury.balance, window.__civicApp.core.taxes.getRates(), window.__civicApp.core.taxRevenue]") == prior
            apply.press("Enter")
            expect(page.get_by_test_id("tax-scenario-summary")).to_contain_text("Last recorded settlement")
            expected = [prior[0], {"residential":0,"commercial":0.25,"industrial":0.125}, prior[2]]
            assert page.evaluate("() => [window.__civicApp.core.treasury.balance, window.__civicApp.core.taxes.getRates(), window.__civicApp.core.taxRevenue]") == expected
            page.get_by_test_id("save").click()
            expect(page.locator("#notification")).to_contain_text("City saved")
            industrial.fill("24")
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            expect(industrial).to_have_value("12.5")
            expect(apply).to_be_disabled()
            print("GOV03_TAX_SCENARIO_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
