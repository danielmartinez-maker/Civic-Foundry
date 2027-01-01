"""Pay for a real firm appeal continuance, and let the deadline run out."""
import re

from playwright.sync_api import expect
from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        page.get_by_test_id("profit-tax").select_option("0.2")
        page.get_by_test_id("tab-economy").click()
        status = page.get_by_test_id("appeal-continuance-status")
        action = page.get_by_test_id("appeal-continuance")
        expect(status).to_contain_text("No unanswered firm appeal")
        expect(action).to_be_disabled()
        game.step(250 - game.save()["clock"]["tick"])
        before = game.save()
        assert before["appeals"]["open"]["until"] == 350
        expect(action).to_be_enabled()
        expect(status).to_contain_text("tick 400")
        action.press("Space")
        after = game.save()
        assert after["appeals"]["open"]["continued"] is True
        assert after["appeals"]["open"]["until"] == 400
        assert after["treasury"]["balance"] == before["treasury"]["balance"] - 250
        assert after["treasury"]["transactions"][-1]["amount"] == -250
        assert after["treasury"]["transactions"][-1]["reason"] == "Firm appeal continuance"
        expect(status).to_contain_text("Already continued. Answer by tick 400")
        expect(action).to_be_disabled()
        undo, redo = page.get_by_test_id("undo"), page.get_by_test_id("redo")
        expect(undo).to_have_attribute("aria-label", re.compile("^Undo Appeal continuance"))
        undo.click()
        assert game.save() == before
        redo.click()
        assert game.save() == after
        game.load(after)
        if not status.is_visible():
            page.get_by_test_id("tab-economy").click()
        expect(action).to_be_disabled()
        expect(status).to_contain_text("Already continued. Answer by tick 400")
        action.evaluate("node => node.click()")
        assert game.save() == after
        game.step(100)
        assert game.save()["appeals"]["open"]["until"] == 400
        game.step(50)
        expired = game.save()["appeals"]
        assert "open" not in expired
        assert expired["remembered"][-1]["tick"] == 400
        assert expired["remembered"][-1]["ending"] == "ignored"
        print(f"LAW06_CONTINUANCE_PASS {width}x{height}: $250, 350→400, exact undo/redo, reload and expiry", flush=True)


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
