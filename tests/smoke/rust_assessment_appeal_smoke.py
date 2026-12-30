"""Exercise a one-bill property assessment correction through the tile Inspector."""
from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        saved = game.save()
        # Test-only surveyed wear in a real occupied city; no approved assessments.
        for building in saved["buildingsV2"]:
            building["lifecycle"]["condition"] = 40.0
        game.load(saved)
        button = game.page.get_by_test_id("review-assessment")
        for lot in saved["buildings"]["items"]:
            x, y = int(lot["x"]), int(lot["y"])
            game.call("inspect", x, y)
            if button.count():
                break
        else:
            raise AssertionError("No occupied surveyed private lot offered review")
        button.click()
        panel = game.page.get_by_test_id("assessment-appeal")
        expect(panel).to_contain_text("Approved: 30%")
        assert not button.count()
        after = game.save()
        assert sum("assessmentDiscount" in b for b in after["buildings"]["items"]) == 1
        game.load(after)
        game.call("inspect", x, y)
        expect(panel).to_contain_text("Approved: 30%")
        game.step(50 - after["clock"]["tick"] % 50)
        assert all("assessmentDiscount" not in b for b in game.save()["buildings"]["items"])
        assert not game.errors, game.errors


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
    print("PROPERTY_ASSESSMENT_SMOKE_PASS both viewports")
