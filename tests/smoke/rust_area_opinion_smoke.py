"""Read actual home opinion through player-drawn reporting areas."""
import re

from playwright.sync_api import expect
from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        initial = game.save()
        homes = sorted({it["buildingId"] for it in initial["residents"]["households"]
                        if "buildingId" in it})
        tiles = {tuple(map(int, home.removeprefix("building:lot:").split(",")))
                 for home in homes}
        inspector = page.locator("#inspector-content")
        match = None
        for x, y in sorted(tiles):
            game.call("inspect", x, y)
            match = re.search(r"Approval of the city: (\d+%) of ([\d,]+ adults?) · (main concern: [^\n]+)",
                              inspector.inner_text())
            if match:
                break
        assert match, "no lived-in home with measured approval"
        home = (x, y)
        approval, adults, concern = match.groups()
        game.use("policy-area", home, home)
        # Independent empty tile, using actual occupied-home coordinates.
        empty = next((a, b) for b in range(game.state()["height"])
                     for a in range(game.state()["width"]) if (a, b) not in tiles)
        game.use("policy-area", empty, empty)
        before = game.save()
        assert len(before["areas"]) == 2
        page.get_by_test_id("tab-city").click()
        report = page.get_by_test_id("area-opinion")
        sample = page.get_by_test_id("sample-area-opinion")
        expect(report).to_contain_text("No opinion area sampled yet.")
        sample.press("Enter")
        expect(sample).to_be_focused()
        expect(report).to_contain_text(f"Opinion at tick {before['clock']['tick']}")
        active = report.locator(".economy-row").filter(has_text="Policy area 1:")
        expect(active.locator("span")).to_have_text(f"Policy area 1: {adults}, {concern}")
        expect(active.locator("strong")).to_have_text(approval)
        expect(report).to_contain_text("Policy area 2: no measured adult opinion")
        expect(report).to_contain_text("not election constituencies or service districts")
        assert game.save() == before
        game.load(before)
        if not report.is_visible():
            page.get_by_test_id("tab-city").click()
        expect(report).to_contain_text("No opinion area sampled yet.")
        sample.press("Enter")
        expect(active).to_contain_text(adults)
        expect(report).to_contain_text("Policy area 2: no measured adult opinion")
        game.call("inspect", *home)
        page.get_by_test_id("area-remove").click()
        if not report.is_visible():
            page.get_by_test_id("tab-city").click()
        sample.press("Enter")
        expect(report).not_to_contain_text("Policy area 1:")
        expect(report).to_contain_text("Policy area 2: no measured adult opinion")
        assert not game.errors, game.errors
        print("POL01_AREA_OPINION_PASS", width, height, adults)


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
