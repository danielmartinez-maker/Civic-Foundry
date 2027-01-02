"""ENV-03: actual depth-selected wells, site output and one regional aquifer."""

import re

from playwright.sync_api import Error, expect
from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height) as game:
        page = game.page
        game.open_plain(24, 16, seed=42, funds=2_000_000)
        inspector = page.locator("#inspector-content")

        def found_site(xs, accepts):
            for y in range(3, 13):
                for x in xs:
                    game.call("inspect", x, y)
                    text = inspector.inner_text()
                    sample = re.search(r"Groundwater: ([\d.]+) m", text)
                    if not sample:
                        continue
                    depth = float(sample[1])
                    if not accepts(depth):
                        continue
                    try:
                        game.use("road-local", (x, y - 1))
                        game.use("water", (x, y))
                    except Error as error:
                        assert "unbuildable terrain" in str(error) or "road occupies cell" in str(error), error
                    else:
                        return (x, y), depth
            raise AssertionError("No legal plant at the requested real depth")

        shallow, shallow_depth = found_site(range(3, 11), lambda depth: depth <= 3)
        deep, deep_depth = found_site(range(13, 21), lambda depth: depth >= 7)
        assert shallow_depth <= 3 < deep_depth
        game.step(10)
        page.get_by_test_id("tab-city").click()
        wells = page.get_by_test_id("wells")
        policy = page.get_by_test_id("site-rated-wells")
        status = page.get_by_test_id("wells-status")
        wells.select_option("deep")
        expect(policy).to_have_value("uniform")
        game.step(10)

        def output(cell):
            game.call("inspect", *cell)
            text = inspector.inner_text()
            measured = re.search(r"Deep wells: (\d+) units/pass", text)
            assert measured, text
            return int(measured[1])

        assert (output(shallow), output(deep)) == (60, 60)
        if not policy.is_visible():
            page.get_by_test_id("tab-city").click()
        before = game.save()
        assert "siteRated" not in before["groundwater"]
        policy.select_option("rated")
        expect(status).to_contain_text("Current eligible site-rated deep wells")
        enabled = game.save()
        assert enabled["groundwater"]["siteRated"] is True
        assert enabled["groundwater"]["level"] == before["groundwater"]["level"]
        assert enabled["treasury"] == before["treasury"]
        assert enabled["waterSupply"] == before["waterSupply"]
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == before
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == enabled
        game.load(enabled)
        if not policy.is_visible():
            page.get_by_test_id("tab-city").click()
        expect(policy).to_have_value("rated")
        game.step(10)
        actual_shallow, actual_deep = output(shallow), output(deep)
        expected_deep = int(60 * (1 - min(9, max(0, deep_depth - 3)) / 18) + 0.5)
        assert actual_shallow == 60 and 0 < actual_deep < 60
        assert actual_deep == expected_deep, (deep_depth, actual_deep, expected_deep)
        expect(inspector).to_contain_text("Deep well site rating enabled; modeled depth:")
        if not status.is_visible():
            page.get_by_test_id("tab-city").click()
        expect(status).to_contain_text(f"can deliver {actual_shallow + actual_deep} units/pass")
        before_month = game.save()
        steps = 50 - before_month["clock"]["tick"] % 50
        game.step(steps)
        settled = game.save()
        expected_level = before_month["groundwater"]["level"] + 0.01 - 0.01 * (actual_shallow + actual_deep) / 60
        assert abs(settled["groundwater"]["level"] - expected_level) < 1e-9, (settled["groundwater"], expected_level)
        game.load(before_month)
        game.step(steps)
        assert game.save() == settled
        if not policy.is_visible():
            page.get_by_test_id("tab-city").click()
        policy.select_option("uniform")
        assert "siteRated" not in game.save()["groundwater"]
        game.step(10)
        assert (output(shallow), output(deep)) == (60, 60)
        print(f"ENV03_SITE_WELLS_PASS {width}x{height}: {shallow_depth}m→{actual_shallow}, {deep_depth}m→{actual_deep}, level={expected_level}")


if __name__ == "__main__":
    for viewport in ((1600, 1000), (1024, 650)):
        check(*viewport)
