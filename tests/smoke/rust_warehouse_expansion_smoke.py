"""LOG-01: actual warehouse shelf, municipal debit and exact undo/reload."""

from copy import deepcopy

from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        page = game.page
        page.get_by_test_id("tab-economy").click()
        page.get_by_label("Warehouse receiving capacity").select_option("shelfSpace")
        for _ in range(100):
            game.call("step", 5)
            original = game.save()
            domain = original["economyDomain"]
            warehouse = next((f for f in domain["firms"]["firms"]
                              if f["archetype"] == "wholesale_logistics"
                              and f["status"] in ("operating", "distressed")), None)
            if warehouse:
                break
        else:
            raise AssertionError("No actual wholesale warehouse opened")
        building = next(b for b in original["buildings"]["items"]
                        if b["id"] == warehouse["buildingId"])
        game.call("inspect", building["x"], building["y"])
        button = page.get_by_test_id("expand-warehouse-capacity")
        expect(button).to_be_visible()
        assert button.get_attribute("data-firm-id") == warehouse["id"]
        capacity = float(button.get_attribute("data-before"))
        expected_inventory = deepcopy(domain["inventories"])
        shelf = next(r["record"] for r in expected_inventory["records"]
                     if r["firmId"] == warehouse["id"]
                     and r["commodity"] == "manufactured_goods")
        assert shelf["storageCapacity"] == capacity
        # Natural stock rating is nominal: the first expansion adds 25%.
        shelf["storageCapacity"] = capacity * 1.25
        assert game.save() == original
        button.press("Enter")
        updated = game.save()
        result = updated["economyDomain"]
        assert updated["treasury"]["balance"] == original["treasury"]["balance"] - 500
        assert result["inventories"] == expected_inventory
        for key in ("freightVehicles", "orders", "firms"):
            assert result[key] == domain[key], key
        assert float(button.get_attribute("data-before")) == capacity * 1.25
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == original
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == updated
        game.load(updated)
        game.call("inspect", building["x"], building["y"])
        expect(button).to_be_visible()
        assert float(button.get_attribute("data-before")) == capacity * 1.25
        assert game.save() == updated
        print(f"WAREHOUSE_EXPANSION_PASS {width}x{height}: {warehouse['id']} {capacity} -> {capacity * 1.25}")


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
