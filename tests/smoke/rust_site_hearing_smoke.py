"""Schedule one actual pending permit's neighborhood hearing."""
from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        sample = page.get_by_test_id("sample-site-hearings")
        report = page.get_by_test_id("site-hearings")
        expect(report).to_contain_text("No permits sampled yet.")
        choice = page.get_by_test_id("site-hearing-permit")
        for _ in range(12):
            before = game.save()
            sample.press("Enter")
            assert game.save() == before
            if choice.is_visible():
                break
            game.step(50)
        else:
            raise AssertionError("no eligible actual pending permit near an occupied home")
        option = choice.locator("option").nth(1)
        value = option.get_attribute("value")
        assert value
        key, filed = value.rsplit("|", 1)
        permit = next(it for it in before["planning"]["entitlements"] if it["key"] == key)
        assert permit["filedTick"] == int(filed)
        assert not permit["variance"] and "siteHearingTick" not in permit
        delay = {15: 50, 10: 25}[permit["zoningTick"] - permit["filedTick"]]
        assert f"+{delay} ticks" in option.inner_text()
        x, y = map(int, permit["lotId"].split(":")[-1].split(","))
        homes = {
            tuple(map(int, house["buildingId"].split(":")[-1].split(",")))
            for house in before["residents"]["households"]
            if house.get("buildingId") and house["people"]
        }
        assert any(abs(a - x) + abs(b - y) == 1 for a, b in homes)
        choice.select_option(value)
        page.get_by_test_id("apply-site-hearing").press("Enter")
        expect(page.locator("#notification")).to_contain_text(f"Site hearing scheduled: {delay} more ticks.")
        expect(sample).to_be_focused()
        after = game.save()
        changed = next(it for it in after["planning"]["entitlements"] if it["key"] == key)
        assert changed["siteHearingTick"] == before["clock"]["tick"]
        assert changed["filedTick"] == permit["filedTick"]
        for field in ("zoningTick", "reviewTick", "permitTick", "expiresTick"):
            assert changed[field] == permit[field] + delay
        assert after["hearings"]["owed"] == before.get("hearings", {}).get("owed", 0) + 300
        assert "since" not in after["hearings"] and after["treasury"] == before["treasury"]
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == before
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == after
        game.load(after)
        if not sample.is_visible():
            page.get_by_test_id("tab-city").click()
        expect(report).to_contain_text("No permits sampled yet.")
        sample.press("Enter")
        if choice.is_visible():
            assert value not in choice.locator("option").evaluate_all("(items) => items.map(it => it.value)")
        assert game.save() == after
        assert not game.errors, game.errors
        print("LAW01_SITE_HEARING_PASS", width, height, key, delay)


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
