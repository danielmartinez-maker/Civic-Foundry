"""ECO-06 actual freight price locks, forward-only policy and save continuation."""

from playwright.sync_api import expect
from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        page = game.page
        tab = page.get_by_test_id("tab-economy")
        tab.click()
        policy = page.get_by_test_id("domestic-price-lock")
        expect(policy).to_have_value("live")
        before = game.save()
        policy.select_option("dispatch")
        active = game.save()
        assert active["economyDomain"]["markets"]["domesticPriceLock"] is True
        assert active["economyDomain"]["freightVehicles"] == before["economyDomain"]["freightVehicles"]
        page.get_by_test_id("undo").click()
        assert game.save() == before
        page.get_by_test_id("redo").click()
        assert game.save() == active
        for _ in range(100):
            game.step(5)
            current = game.save()
            trucks = current["economyDomain"]["freightVehicles"]["vehicles"]
            local = [v["shipment"] for v in trucks if v["shipment"].get("lockedIndex") is not None]
            if local:
                break
        else:
            raise AssertionError("No actual domestic locked freight dispatched")
        for freight in local:
            assert freight["originKind"] == freight["destinationKind"] == "firm"
            assert 0.7 <= freight["lockedIndex"] <= 1.4
        for v in trucks:
            cargo = v["shipment"]
            if "gateway" in (cargo["originKind"], cargo["destinationKind"]):
                assert "lockedIndex" not in cargo
        game.load(current)
        assert game.save() == current
        if not policy.is_visible():
            tab.click()
        expect(policy).to_have_value("dispatch")
        policy.select_option("live")
        off = game.save()
        assert "domesticPriceLock" not in (off["economyDomain"].get("markets") or {})
        assert off["economyDomain"]["freightVehicles"] == current["economyDomain"]["freightVehicles"]
        game.step(100)
        future = game.save()
        game.load(off)
        game.step(100)
        assert game.save() == future
        print(f"ECO06_PRICE_LOCK_PASS {width}x{height}: {len(local)} actual locked trucks")


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
