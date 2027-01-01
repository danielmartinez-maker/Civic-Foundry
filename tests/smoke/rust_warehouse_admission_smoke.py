"""LOG-01: play an existing warehouse, select admission limits and reopen its city."""

from playwright.sync_api import expect

from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        page = game.page
        tab = page.get_by_test_id("tab-economy")
        tab.click()
        policy = page.get_by_label("Warehouse receiving capacity")
        expect(policy).to_have_value("unrestricted")

        for _ in range(100):
            game.call("step", 5)
            save = game.save()
            economy = save["economyDomain"]
            warehouse = next((f for f in economy["firms"]["firms"]
                              if f["archetype"] == "wholesale_logistics"
                              and f["status"] in ("operating", "distressed")), None)
            if warehouse:
                break
        else:
            raise AssertionError("No wholesale warehouse opened in 500 ticks")
        building = next(b for b in save["buildings"]["items"] if b["id"] == warehouse["buildingId"])
        assert "warehouseAdmission" not in economy["freightVehicles"]

        receiving = page.get_by_label("When firms accept deliveries")
        receiving.select_option("late")
        policy.select_option("shelfSpace")
        enabled = game.save()
        assert enabled["saveFormat"] == 2
        assert enabled["economyDomain"]["freightVehicles"]["warehouseAdmission"] == "shelfSpace"
        assert enabled["economyDomain"]["freightVehicles"]["receivingWindow"] == "late"
        game.load(enabled)
        if not policy.is_visible():
            tab.click()
        expect(policy).to_have_value("shelfSpace")
        expect(receiving).to_have_value("late")

        before = game.call("save")
        game.call("inspect", building["x"], building["y"])
        inspector = page.locator("#inspector-content")
        for phrase in ("Warehouse shelf limits: on", "shelf limit", "inbound",
                       "held for returns", "room for dispatch"):
            expect(inspector).to_contain_text(phrase)
        assert game.call("save") == before

        if not policy.is_visible():
            tab.click()
        policy.select_option("unrestricted")
        assert "warehouseAdmission" not in game.save()["economyDomain"]["freightVehicles"]
        print(f"RUST_WAREHOUSE_ADMISSION_PASS {width}x{height}: {warehouse['id']}")


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
