"""LOG-02: real Treasury contract and existing fleet capacity, with exact undo/reload."""

from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        game.open_plain(24, 16, seed=42, funds=10_000)
        game.call("setSpeed", 0)
        page = game.page
        tab = page.get_by_test_id("tab-economy")
        tab.click()
        button = page.get_by_test_id("expand-freight-slots")
        status = page.get_by_test_id("freight-expansion-status")
        original = game.save()
        capacity = original["economyDomain"]["freightVehicles"]["dispatchCapacity"]
        expect(status).to_contain_text(f"{capacity} to {capacity + 5}")
        expect(button).to_have_text("Buy 5 freight slots for $2,500")
        button.press("Enter")
        updated = game.save()
        fleet = updated["economyDomain"]["freightVehicles"]
        assert fleet["dispatchCapacity"] == capacity + 5
        assert fleet["vehicles"] == original["economyDomain"]["freightVehicles"]["vehicles"]
        assert fleet["nextVehicleId"] == original["economyDomain"]["freightVehicles"]["nextVehicleId"]
        assert updated["treasury"]["balance"] == original["treasury"]["balance"] - 2500
        assert updated["economyDomain"]["orders"] == original["economyDomain"]["orders"]
        expect(status).to_contain_text(f"{capacity + 5} to {capacity + 10}")
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == original
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == updated
        game.load(updated)
        if not button.is_visible():
            tab.click()
        expect(status).to_contain_text(f"{capacity + 5} to {capacity + 10}")
        assert game.save() == updated
        # Preserve an existing higher-capacity save; the purchase ceiling is
        # not a retrospective cap on old cities and must not alter their fleet.
        updated["economyDomain"]["freightVehicles"]["dispatchCapacity"] = 201
        game.load(updated)
        if not button.is_visible():
            tab.click()
        expect(button).to_be_disabled()
        expect(status).to_contain_text("200-slot limit")
        assert game.save()["economyDomain"]["freightVehicles"]["dispatchCapacity"] == 201
        game.open_plain(24, 16, seed=42, funds=2499)
        if not button.is_visible():
            tab.click()
        expect(button).to_be_disabled()
        expect(status).to_contain_text("cannot afford")
    print(f"FREIGHT_EXPANSION_PASS {width}x{height}")


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
