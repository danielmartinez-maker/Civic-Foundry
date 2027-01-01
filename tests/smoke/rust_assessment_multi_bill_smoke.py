"""Exercise an opt-in multi-bill assessment decision through the actual Inspector."""
from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        saved = game.save()
        for building in saved["buildingsV2"]:
            building["lifecycle"]["condition"] = 40.0
        game.load(saved)
        panel = game.page.get_by_test_id("assessment-appeal")
        original = game.page.get_by_test_id("review-assessment")
        for lot in saved["buildings"]["items"]:
            x, y = int(lot["x"]), int(lot["y"])
            game.call("inspect", x, y)
            if original.count():
                break
        else:
            raise AssertionError("No occupied surveyed private lot offered review")
        duration = panel.get_by_label("Appeal duration")
        extended = panel.get_by_test_id("review-assessment-multiple")
        expect(duration).to_be_visible()
        expect(extended).to_be_visible()
        duration.select_option("3")
        extended.focus()
        game.page.keyboard.press("Enter")
        expect(panel).to_contain_text("Approved: 30%")
        expect(panel).to_contain_text("3 bills remaining")
        expect(panel.get_by_role("heading")).to_be_focused()
        expect(original).to_have_count(0)
        expect(extended).to_have_count(0)
        after = game.save()
        assert after["treasury"] == saved["treasury"]
        def row(city):
            return next(b for b in city["buildings"]["items"] if b["x"] == x and b["y"] == y)
        assert row(after)["assessmentDiscount"] == 30
        assert row(after)["assessmentBillsRemaining"] == 3
        game.load(after)
        game.call("inspect", x, y)
        assert game.save() == after
        for remaining in (2, 1, 0):
            game.step(50 - game.state()["tick"] % 50)
            current = row(game.save())
            if remaining:
                assert current["assessmentDiscount"] == 30
                assert current.get("assessmentBillsRemaining", 1) == remaining
                expect(panel).to_contain_text(f"{remaining} bill{'s' if remaining > 1 else ''} remaining")
            else:
                assert "assessmentDiscount" not in current
                assert "assessmentBillsRemaining" not in current
                expect(panel).not_to_contain_text("Approved:")
        assert not game.errors, game.errors
        print(f"ASSESSMENT_MULTI_BILL_PASS {width}x{height}: 3 actual bills, exact reload and treasury unchanged on approval")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
