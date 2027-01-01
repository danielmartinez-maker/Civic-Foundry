"""LOG-02: actual freight dispatch policy and conserved city save continuation."""

from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        page = game.page
        tab = page.get_by_test_id("tab-economy")
        tab.click()
        policy = page.get_by_label("Freight dispatch priority")
        status = page.get_by_test_id("freight-dispatch-status")
        expect(policy).to_have_value("supplyFirst")
        assert "dispatchOrdering" not in game.save()["economyDomain"]["freightVehicles"]
        policy.select_option("oldestFirst")
        expect(status).to_contain_text("fleet slots")
        before = game.save()
        assert before["economyDomain"]["freightVehicles"]["dispatchOrdering"] == "oldestFirst"
        game.step(100)
        after = game.save()
        game.load(before)
        if not policy.is_visible():
            tab.click()
        expect(policy).to_have_value("oldestFirst")
        game.step(100)
        assert game.save() == after
        policy.select_option("largestFirst")
        expect(status).to_contain_text("waiting")
        assert game.save()["economyDomain"]["freightVehicles"]["dispatchOrdering"] == "largestFirst"
        policy.select_option("supplyFirst")
        assert "dispatchOrdering" not in game.save()["economyDomain"]["freightVehicles"]
        print(f"FREIGHT_DISPATCH_PASS {width}x{height}")


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
