"""Adopt a real construction budget, build roads, and check the Treasury and reload."""

import re

from playwright.sync_api import Error as PlaywrightError, expect

from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height) as game:
        game.open_plain(28, 16, seed=108, funds=500_000)
        game.call("setSpeed", 0)
        page = game.page
        tab = page.get_by_test_id("tab-budget")
        tab.click()
        field = page.get_by_role("textbox", name="Monthly limit ($)")
        apply = page.get_by_role("button", name="Apply road limit")
        state = page.get_by_test_id("road-appropriation-status")
        feedback = page.get_by_test_id("road-appropriation-feedback")
        expect(field).to_be_visible()
        expect(state).to_contain_text("No limit.")
        field.fill("92.83")
        apply.press("Space")
        expect(feedback).to_have_text("Road construction limit saved.")
        expect(state).to_contain_text("$92.83 left")
        before = game.save()
        assert before["treasury"]["balance"] == 500_000
        undo, redo = page.get_by_test_id("undo"), page.get_by_test_id("redo")
        expect(undo).to_have_attribute("aria-label", re.compile("^Undo Road construction limit"))
        undo.click()
        expect(state).to_contain_text("No limit.")
        assert "roadAppropriation" not in game.save()["treasury"]
        redo.click()
        expect(state).to_contain_text("$92.83 left")
        assert game.save() == before
        game.use("road-local", (11, 7), (12, 7))
        paid = game.save()
        expect(state).to_contain_text("$92.83 paid; $0.00 left")
        assert paid["treasury"]["balance"] == 499_907.17
        assert paid["treasury"]["transactions"][-1]["amount"] == -92.83
        assert paid["treasury"]["roadAppropriation"]["spentCents"] == 9_283
        try:
            game.use("road-local", (13, 7))
        except PlaywrightError as refused:
            assert "monthly road appropriation exceeded" in str(refused)
        else:
            raise AssertionError("new road exceeded the adopted appropriation")
        assert game.save() == paid, "a refused road altered the city"

        field.fill("")
        apply.click()
        expect(feedback).to_contain_text("Change it next month")
        game.load(paid)
        if not field.is_visible():
            tab.click()
        expect(field).to_have_value("92.83")
        expect(state).to_contain_text("$92.83 paid; $0.00 left")
        game.step(50 - paid["clock"]["tick"] % 50)
        expect(state).to_contain_text("$0.00 paid; $92.83 left")
        game.use("road-local", (13, 7))
        renewed = game.save()["treasury"]["roadAppropriation"]
        assert renewed["spentCents"] == 5_436
        assert renewed["period"] == paid["treasury"]["roadAppropriation"]["period"] + 1
        print(f"GOV01_APPROPRIATION_PASS {width}x{height}: $92.83 debit, refusal, reload, renewal")


if __name__ == "__main__":
    for width, height in ((1600, 1000), (1024, 650)):
        check(width, height)
