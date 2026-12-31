"""Buy catch-up lessons, earn them, restore an unfinished school month."""
from playwright.sync_api import expect

from rust_game import open_game


def main() -> None:
    for width, height in ((1600, 1000), (1024, 650)):
        with open_game(width, height, start="play-living") as game:
            game.call("setSpeed", 0)
            game.step(150)
            game.page.get_by_test_id("tab-city").click()
            select = game.page.get_by_test_id("catch-up")
            status = game.page.get_by_test_id("catch-up-status")
            expect(select).to_have_value("none")
            select.select_option("offered")
            expect(status).to_contain_text("Funded")
            before = game.save()
            assert before["attendance"]["catchUp"] is True
            assert "recovered" not in before["attendance"]
            game.step(50)
            result = game.save()
            assert 0 < result["attendance"]["recovered"] < 0.25
            earned = result["attendance"]["recovered"]
            game.load(before)
            expect(select).to_have_value("offered")
            game.step(50)
            assert game.save() == result
            select.select_option("none")
            assert game.save()["attendance"]["recovered"] == earned
            game.step(50)
            assert "recovered" not in game.save()["attendance"]
            print("CATCH_UP_PASS", width, height, earned)


if __name__ == "__main__":
    main()
