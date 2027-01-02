"""Sponsor a real staffed manufacturer research contract and preserve its books."""
from copy import deepcopy

from playwright.sync_api import expect

from rust_game import open_game


def account(save, firm_id):
    return next(it for it in save["firmAccounts"]["accounts"] if it["firmId"] == firm_id)


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.evaluate("() => document.activeElement.blur()")
        page.keyboard.press("x")
        game.call("lookAt", 50, 40)
        game.click_cell(50, 40)
        expect(page.locator("#notification")).to_contain_text("College placed.")
        game.call("inspect", 50, 40)
        page.get_by_test_id("research-effort").select_option("Leading")
        page.get_by_test_id("research-fund").click()

        button = page.get_by_test_id("private-research-contract")
        selected = None
        panel = page.get_by_test_id("private-research")
        for _ in range(100):
            game.step(10)
            save = game.save()
            for firm in save["economyDomain"]["firms"]["firms"]:
                if (
                    firm["archetype"] in {"light_manufacturing", "assembly_manufacturing"}
                    and firm["status"] == "operating"
                    and firm["filledJobs"] > 0
                ):
                    x, y = map(int, firm["buildingId"].split(":")[-1].split(","))
                    game.call("inspect", x, y)
                    if panel.is_visible() and "cannot pay and keep its payroll reserve" in panel.inner_text():
                        selected = (save, firm, x, y)
                        break
            if selected:
                break
        assert selected is not None, "No actual staffed operating manufacturer was cash constrained"
        uncapitalized, firm, x, y = selected
        firm_id = firm["id"]
        expect(panel).to_contain_text("cannot pay and keep its payroll reserve")
        expect(button).to_have_count(0)
        assert game.save() == uncapitalized

        # Explicit test-only private capital from the existing region into the
        # real firm, with a matching sector earned flow as in the equipment test.
        # No manufactured staffing or knowledge, and no Treasury credit.
        capital = deepcopy(uncapitalized)
        contribution = 50_000
        original = account(uncapitalized, firm_id)
        actual = account(capital, firm_id)
        sector = actual["sector"]
        actual["cash"] += contribution
        capital["firmAccounts"]["balances"]["region"] -= contribution
        capital["economyDomain"]["sectors"]["open"][sector]["flows"]["earned"] += contribution
        game.load(capital)
        assert account(game.save(), firm_id)["cash"] == original["cash"] + contribution
        assert game.save()["firmAccounts"]["balances"]["region"] == capital["firmAccounts"]["balances"]["region"]
        assert game.save()["economyDomain"]["sectors"]["open"][sector]["flows"]["earned"] == capital["economyDomain"]["sectors"]["open"][sector]["flows"]["earned"]
        assert game.save()["treasury"] == uncapitalized["treasury"]
        assert game.save()["research"] == uncapitalized["research"]
        assert next(it for it in game.save()["economyDomain"]["firms"]["firms"] if it["id"] == firm_id)["filledJobs"] == firm["filledJobs"]
        game.call("inspect", x, y)
        expect(button).to_be_visible()
        price = int(button.get_attribute("data-fee"))
        staff = int(button.get_attribute("data-staff"))
        gain = float(button.get_attribute("data-gain"))
        assert 1 <= staff <= min(16, firm["filledJobs"]) and price == 50 * staff
        before = game.save()
        button.focus()
        page.keyboard.press("Enter")
        expect(page.locator("#notification")).to_contain_text("Private research sponsored")
        expect(page.locator("#private-research-heading")).to_be_focused()
        expect(page.get_by_test_id("private-research")).to_contain_text("already sponsored")
        expect(button).to_have_count(0)
        after = game.save()
        old, new = account(before, firm_id), account(after, firm_id)
        assert old["cash"] - new["cash"] == price
        assert old["debt"] == new["debt"] and old["last"] == new["last"]
        assert before["treasury"] == after["treasury"]
        assert after["firmAccounts"]["balances"]["region"] - before["firmAccounts"]["balances"]["region"] == price
        assert after["firmAccounts"]["flows"]["research"] - before["firmAccounts"]["flows"].get("research", 0) == price
        sector = old["sector"]
        old_spent = before["economyDomain"]["sectors"]["open"][sector]["flows"]["spent"]
        new_spent = after["economyDomain"]["sectors"]["open"][sector]["flows"]["spent"]
        assert new_spent - old_spent == price
        assert abs(after["research"]["knowledge"] - before["research"]["knowledge"] - gain) < 1e-12
        assert after["research"]["privateContract"]["feeCents"] == price

        page.get_by_test_id("undo").press("Enter")
        assert game.save() == before
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == after
        game.load(after)
        game.call("inspect", x, y)
        expect(page.get_by_test_id("private-research")).to_contain_text("already sponsored")
        assert game.save() == after
        game.step(50)
        expected = game.save()
        game.load(after)
        game.step(50)
        assert game.save() == expected
        assert not game.errors, game.errors
        print(f"PRIVATE_RESEARCH_PASS {width}x{height}: {price} cents, {staff} staffed")


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
