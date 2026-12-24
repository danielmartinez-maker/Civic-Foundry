"""Check that the rendered district procurement rows bind to their own facility."""

from __future__ import annotations

import re

from playwright.sync_api import expect

from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        save = game.save()
        facilities = save["services"]["facilities"]
        assert len(facilities) >= 2
        by_id = {service["id"]: service for service in facilities}
        for upkeep in save["civicInstitutions"]["facilities"]:
            upkeep["condition"] = 57
            if by_id[upkeep["facilityId"]]["type"] in ("fire_station", "clinic"):
                # The living-city fire station and clinic have fleets; its
                # elementary school must retain fleet condition 100.
                upkeep["fleetCondition"] = 59
        game.load(save)
        before = game.call("save")
        source = facilities[0]

        def show():
            game.call("inspect", int(source["x"]), int(source["y"]))
            details = page.get_by_test_id("service-districts")
            details.locator("summary").click()
            expect(details.get_by_test_id("service-district-select")).to_be_visible()
            return details

        details = show()
        toggle = details.get_by_label("Include all districts")
        toggle.check()
        rows = details.get_by_test_id("service-procurement").locator("li")
        assert rows.count() >= 2
        expected = [row.get_by_role("button").inner_text() for row in rows.all()]
        # Exercise a nondefault district, citywide retry, refresh, and a real
        # button event. The second render must not reuse stale target indices.
        district = details.get_by_test_id("service-district-select")
        if district.locator("option").count() > 1:
            selected = district.input_value()
            alternate = next(
                option.get_attribute("value")
                for option in district.locator("option").all()
                if option.get_attribute("value") != selected
            )
            toggle.uncheck()
            district.select_option(alternate)
            toggle.check()
        details.get_by_role("button", name="Refresh district report").click()
        assert [row.get_by_role("button").inner_text() for row in rows.all()] == expected
        for at in (len(expected) - 1, 0):
            button = rows.nth(at).get_by_role("button")
            coords = re.search(r"\((\d+), (\d+)\)$", expected[at])
            assert coords is not None, expected[at]
            x, y = map(int, coords.groups())
            button.click()
            assert game.state()["selected"] == {"x": x, "y": y}
            assert game.call("save") == before
            if at != 0:
                details = show()
                details.get_by_label("Include all districts").check()
                rows = details.get_by_test_id("service-procurement").locator("li")
        print(f"CIV02_PROCUREMENT_BINDING_PASS {width} {height}")


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
