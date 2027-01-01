"""LOG-04: actual last-mile policy, journal, independent freight settings and save replay."""

from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        tab = page.get_by_test_id("tab-economy")
        tab.click()
        policy = page.get_by_test_id("loading-overflow")
        status = page.get_by_test_id("loading-overflow-status")
        expect(policy).to_have_value("streetFallback")
        expect(status).to_contain_text("unload on the street")
        fleet = lambda: game.save()["economyDomain"]["freightVehicles"]
        assert "loadingOverflow" not in fleet()
        page.get_by_test_id("freight-dispatch-order").select_option("oldestFirst")
        page.get_by_test_id("receiving-window").select_option("late")
        page.get_by_test_id("warehouse-admission").select_option("shelfSpace")
        before = game.save()
        policy.select_option("returnAndRetry")
        expect(status).to_contain_text("return cargo and retry the same order")
        opted = game.save()
        assert fleet()["loadingOverflow"] == "returnAndRetry"
        assert fleet()["dispatchOrdering"] == "oldestFirst"
        assert fleet()["receivingWindow"] == "late"
        assert fleet()["warehouseAdmission"] == "shelfSpace"
        # Selecting policy does not cancel an already assigned shipment, spend, or move time.
        assert opted["clock"] == before["clock"]
        assert opted["treasury"] == before["treasury"]
        assert fleet()["vehicles"] == before["economyDomain"]["freightVehicles"]["vehicles"]
        assert opted["economyDomain"]["orders"] == before["economyDomain"]["orders"]

        page.get_by_test_id("undo").click()
        expect(policy).to_have_value("streetFallback")
        assert game.save() == before
        page.get_by_test_id("redo").click()
        expect(policy).to_have_value("returnAndRetry")
        assert game.save() == opted

        game.step(100)
        after = game.save()
        game.load(opted)
        if not policy.is_visible():
            tab.click()
        expect(policy).to_have_value("returnAndRetry")
        game.step(100)
        assert game.save() == after
        policy.select_option("streetFallback")
        expect(status).to_contain_text("unload on the street")
        assert "loadingOverflow" not in fleet()
        print(f"LOADING_OVERFLOW_PASS {width}x{height}")


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
