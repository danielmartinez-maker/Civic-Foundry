"""Verify the production Budget drawer reads actual treasury postings."""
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
            original = page.evaluate("""() => {
              const app = window.__civicApp;
              app.core.clock.setSpeed(0);
              app.core.treasury.restore(100, []);
              return app.core.treasury.balance;
            }""")
            assert original == 100
            page.locator('[data-dock-tab="budget"]').click()
            reserve = page.get_by_test_id("depot-operating-reserve")
            expect(reserve).to_contain_text("Cash above reserve: $100.00.")
            expect(reserve).to_contain_text("Bus Depot: $12,000.00")
            audit = page.get_by_test_id("recent-cash-audit")
            expect(audit).to_contain_text("No cash postings to reconcile yet.")
            snapshot = page.evaluate("""() => {
              const account = window.__civicApp.core.treasury;
              account.credit(50, 'Fixture receipts');
              if (!account.tryDebit(12.5, 'Fixture work')) throw new Error('fixture debit');
              if (account.tryDebit(150, 'Rejected debit')) throw new Error('overspend');
              return JSON.stringify([account.balance, account.transactions]);
            }""")
            page.get_by_role("button", name="Refresh depot reserve").focus()
            page.keyboard.press("Enter")
            expect(reserve).to_contain_text("Cash above reserve: $137.50.")
            page.get_by_role("button", name="Refresh cash audit").focus()
            page.keyboard.press("Enter")
            expect(audit).to_contain_text("Checked 1 balance transition in 2 of 2 postings.")
            expect(audit).to_contain_text("In: $50.00 · Out: $12.50 · Net posted: $37.50")
            expect(audit).to_contain_text("The last posting matches current cash.")
            audit.get_by_text("Show recent postings").click()
            expect(audit.get_by_role("listitem").first).to_contain_text("Fixture work")
            expect(audit.get_by_role("listitem")).to_have_count(2)
            assert page.evaluate("""() => {
              const a = window.__civicApp.core.treasury;
              return JSON.stringify([a.balance, a.transactions]);
            }""") == snapshot
            page.evaluate("""() => window.__civicApp.save()""")
            expect(page.locator("#notification")).to_contain_text("City saved")
            page.evaluate("""() => window.__civicApp.core.treasury.credit(1, 'Unsaved')""")
            page.evaluate("""() => window.__civicApp.load()""")
            expect(page.locator("#notification")).to_contain_text("City loaded")
            expect(audit).to_contain_text("Current cash: $137.50")
            expect(reserve).to_contain_text("Cash above reserve: $137.50.")
            assert page.evaluate("""() => {
              const a = window.__civicApp.core.treasury;
              return JSON.stringify([a.balance, a.transactions]);
            }""") == snapshot
            statement = page.get_by_test_id("municipal-cash-statement")
            statement.get_by_text("Municipal cash statement").focus()
            page.keyboard.press("Enter")
            expect(statement).to_contain_text("Unclassified postings")
            expect(statement).to_contain_text("In $50.00 · Out $12.50 · Net $37.50")
            page.evaluate("""() => {
              const { treasury, economy } = window.__civicApp.core;
              economy.settle(treasury, {residential: 4, commercial: 1, industrial: 0, total: 5}, 200);
            }""")
            page.get_by_role("button", name="Refresh cash audit").focus()
            page.keyboard.press("Enter")
            expect(statement).to_contain_text("due $200.00 · paid $142.50 · unpaid $57.50.")
            expect(statement).to_contain_text("In $5.00 · Out $142.50 · Net -$137.50")
            print("GOV05_RECENT_CASH_AUDIT_SMOKE_PASS", width, height)
            page.close()
        browser.close()
    assert not errors, errors


if __name__ == "__main__":
    main()
