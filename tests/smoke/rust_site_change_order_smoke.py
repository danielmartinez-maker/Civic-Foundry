"""A site order in the real Inspector, including withdrawal and save round-trip."""
from __future__ import annotations

from playwright.sync_api import expect
from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        saved = game.save()
        # The center of this footprint is inside a real standing building.
        building = next(b for b in saved["buildingsV2"] if b["status"] == "occupied")
        ident = building["id"]
        points = building["footprint"]
        x, y = [int(sum(p[axis] for p in points) / len(points) // 20) for axis in ("x", "y")]
        saved["reconstruction"] = {"first": "homes", "damage": {ident: [2, 1, 0]}, "owed": 0}
        game.load(saved)

        def inspect():
            game.call("inspect", x, y)
            return game.page.get_by_test_id("rebuild-site-order")

        button = inspect()
        expect(button).to_have_text("Approve strengthening for this building")
        funds = game.state()["funds"]
        button.press("Enter")
        expect(button).to_have_text("Withdraw this change order")
        after = game.save()
        assert after["reconstruction"]["siteOrders"] == [[ident, building["grossFloorAreaM2"] * 5]]
        assert after["reconstruction"]["owed"] == 0 and game.state()["funds"] == funds
        game.load(after)
        inspect().click()
        expect(button).to_have_text("Approve strengthening for this building")
        assert "siteOrders" not in game.save()["reconstruction"]
        assert game.state()["funds"] == funds
    print(f"BLD04_SITE_ORDER_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
