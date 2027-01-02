"""BLD-07: build a public stadium with real bounded commissioning."""

from playwright.sync_api import expect
from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        before = game.save()
        page.evaluate("() => document.activeElement.blur()")
        expect(page.locator("#stadium-commissioning-options")).to_be_hidden()
        page.keyboard.press("f")
        expect(page.get_by_test_id("tool-stadium")).to_have_attribute("aria-pressed", "true")
        option = page.get_by_test_id("tool-stadium-commission-400")
        expect(option).to_be_visible()
        option.click()
        expect(option).to_have_attribute("aria-pressed", "true")
        game.call("lookAt", 50, 40)
        game.click_cell(50, 40)
        built = game.save()
        due = before["clock"]["tick"] + 400
        assert built["stadium"]["commissioningUntil"] == due
        assert built["treasury"]["balance"] == before["treasury"]["balance"] - 120000
        game.call("inspect", 50, 40)
        expect(page.get_by_test_id("stadium")).to_contain_text(f"Closed until tick {due}")
        expect(page.get_by_test_id("stadium-price")).to_have_count(0)
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == before
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == built
        game.load(built)
        assert game.save() == built
        game.step(due - 1 - game.save()["clock"]["tick"])
        waiting = game.save()
        assert waiting["stadium"].get("matches", []) == []
        assert waiting["stadium"]["commissioningUntil"] == due
        game.call("inspect", 50, 40)
        expect(page.get_by_test_id("stadium")).to_contain_text("No match tickets during commissioning")
        next_match = ((due + 199) // 200) * 200
        game.step(next_match - waiting["clock"]["tick"])
        opened = game.save()
        [match] = opened["stadium"]["matches"]
        assert match["tick"] == next_match and 0 < match["people"] <= 1200
        game.call("inspect", 50, 40)
        expect(page.get_by_test_id("stadium-price")).to_be_visible()
        game.load(opened)
        assert game.save() == opened
    print(f"BLD07_STADIUM_COMMISSIONING_PASS {width}x{height}")


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
