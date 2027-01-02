"""Observe actual high-school preparation and restore the same monthly city."""
from playwright.sync_api import expect

from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        game.use("service-high-school", (50, 40))
        game.step(100)
        page.get_by_test_id("tab-city").click()
        mode = page.get_by_test_id("school-preparation")
        expect(mode).to_have_value("none")
        mode.select_option("offered")
        before = game.save()
        assert before["attendance"]["preparation"] is True
        assert all(not home.get("preparation") for home in before["residents"]["households"])

        game.step(50)
        earned = game.save()
        homes = earned["residents"]["households"]
        samples = [
            (home, sample)
            for home in homes
            for sample in home.get("preparation", [])
        ]
        assert samples and all(sample["months"] == 1 for _, sample in samples)
        assert all(
            sample["person"] in {person[0] for person in home["people"]}
            and 0 <= sample["earned"] <= 1000
            for home, sample in samples
        )
        active = next(home for home, sample in samples if sample["earned"] > 0 and home.get("buildingId"))
        x, y = map(int, active["buildingId"].split(":")[-1].split(","))
        game.call("inspect", x, y)
        expect(page.locator("#inspector-content")).to_contain_text("modeled preparation")
        game.load(before)
        if not mode.is_visible():
            page.get_by_test_id("tab-city").click()
        expect(mode).to_be_visible()
        expect(mode).to_have_value("offered")
        game.step(50)
        assert game.save() == earned

        expect(mode).to_be_visible()
        mode.select_option("none")
        assert "preparation" not in game.save()["attendance"]
        assert game.save()["residents"] == earned["residents"]
        assert not game.errors, game.errors
        print("PUPIL_PREPARATION_PASS", width, height, len(samples))


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
