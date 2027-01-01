"""Exercise resident-only enrollment in a real city and reload the decision."""
from playwright.sync_api import expect

from rust_game import open_game


def trips_from(save: dict, home: tuple[int, int]) -> list:
    return [
        trip for trip in save.get("schoolRuns", [])
        if (trip["x"], trip["y"]) == home
    ]


def main() -> None:
    for width, height in ((1600, 1000), (1024, 650)):
        with open_game(width, height, start="play-living") as game:
            page = game.page
            game.call("setSpeed", 0)
            game.step(100)
            before = game.save()
            first = next(it for it in before["schoolRuns"] if it["pupils"] > 0)
            home = (int(first["x"]), int(first["y"]))
            game.use("policy-area", home, home)
            game.call("inspect", *home)
            select = page.get_by_test_id("area-school-enrollment")
            expect(select).to_have_value("open")
            assert "localSchools" not in game.save()["areas"][0]
            select.select_option("residents")
            page.get_by_test_id("area-set-rules").click()
            expect(select).to_have_value("residents")
            expect(page.get_by_test_id("area-rules")).to_contain_text("No seats outside")
            boundary = game.save()
            assert boundary["areas"][0]["localSchools"] is True
            game.step(10)
            restricted = game.save()
            assert not trips_from(restricted, home)
            assert restricted["schoolRuns"], "the policy must not close other schools"
            game.load(boundary)
            game.call("inspect", *home)
            expect(select).to_have_value("residents")
            game.step(10)
            assert game.save() == restricted
            page.get_by_test_id("area-remove").click()
            game.step(10)
            reopened = game.save()
            assert "areas" not in reopened
            assert trips_from(reopened, home)
            assert not game.errors, game.errors
            print("SCHOOL_DISTRICT_PASS", width, height, home, len(trips_from(reopened, home)))


if __name__ == "__main__":
    main()
