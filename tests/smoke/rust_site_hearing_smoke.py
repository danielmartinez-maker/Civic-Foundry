"""Schedule one actual pending permit's neighborhood hearing."""
import re

from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        # Grow an actual town with the established plain-map service layout.
        # A second parallel road creates a different legal frontage above homes.
        game.open_plain(40, 24, seed=6060, funds=2_000_000)
        game.use("road-collector", (0, 12), (39, 12))
        game.use("road-collector", (0, 9), (39, 9))
        game.use("road-local", (2, 9), (2, 12))
        game.use("zone-residential", (4, 11), (14, 11))
        game.use("zone-commercial", (20, 11), (27, 11))
        game.use("zone-industrial", (28, 11), (36, 11))
        for tool, places in {
            "power": (6, 10, 14), "water": (18, 22, 26), "landfill": (30, 33, 36),
        }.items():
            for x in places:
                game.use(tool, (x, 13))
        for _ in range(140):
            game.step(10)
            original = game.save()
            homes = {
                tuple(map(int, house["buildingId"].split(":")[-1].split(",")))
                for house in original["residents"]["households"]
                if house.get("buildingId") and house["people"]
            }
            if homes:
                break
        else:
            raise AssertionError("no actual occupied home")
        # Apartments use a distinct R5 cadastral district but real residential
        # demand. Unlike commercial zoning in a tiny town, this attracts bids.
        candidates = {(x, 10) for x, y in homes if y == 11 and 4 <= x <= 14}
        assert candidates
        original_parcels = {it["id"] for it in original["urbanFabric"]["parcels"]}
        for cell in sorted(candidates):
            game.use("zone-apartments", cell)
        new_parcels = {
            it["id"] for it in game.save()["urbanFabric"]["parcels"]
        } - original_parcels
        assert new_parcels, "actual apartment frontage zoning did not produce parcels"
        page.get_by_test_id("tab-city").click()
        sample = page.get_by_test_id("sample-site-hearings")
        report = page.get_by_test_id("site-hearings")
        expect(report).to_contain_text("No permits sampled yet.")
        choice = page.get_by_test_id("site-hearing-permit")
        for _ in range(121):
            before = game.save()
            sample.press("Enter")
            assert game.save() == before
            if choice.is_visible():
                break
            # Genuine filing is valid for only 10/15 ticks; auctions run every ten.
            game.step(5)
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
        coordinates = re.search(r"lot \((\d+), (\d+)\), neighbor \((\d+), (\d+)\)", option.inner_text())
        assert coordinates, option.inner_text()
        x, y, neighbor_x, neighbor_y = map(int, coordinates.groups())
        assert (x, y) in candidates
        assert permit["lotId"] in new_parcels
        assert permit["lotId"] in {it["id"] for it in before["urbanFabric"]["parcels"]}
        homes = {
            tuple(map(int, house["buildingId"].split(":")[-1].split(",")))
            for house in before["residents"]["households"]
            if house.get("buildingId") and house["people"]
        }
        assert (neighbor_x, neighbor_y) in homes
        assert abs(neighbor_x - x) + abs(neighbor_y - y) == 1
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
