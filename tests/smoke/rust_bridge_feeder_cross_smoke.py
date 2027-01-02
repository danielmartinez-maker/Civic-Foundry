"""Independent actual bridge pavement and power feeder edits share Inspector and history."""

from playwright.sync_api import expect
from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-valley") as game:
        page = game.page
        paused = game.save()
        paused["clock"]["speed"] = 0
        game.load(paused)
        # Same buildable road frontage as the shipped Mountain Valley map smoke.
        plant = (44, 35)
        game.use("power", plant)
        before = game.save()
        station = next(it for it in before["utilities"]["facilities"]
                       if (it["x"], it["y"]) == plant)
        coordinates = before["roads"]["cells"]
        assert all(r["x"] == int(r["x"]) and r["y"] == int(r["y"]) for r in coordinates)
        road = sorted((int(r["x"]), int(r["y"])) for r in coordinates)
        water = []
        for x, y in road:
            game.call("inspect", x, y)
            if "Bridge over water" in page.locator("#inspector-content").inner_text():
                water.append((x, y))
        assert water
        bridge = water[0]
        link = next((a, b) for a, b in zip(road, road[1:])
                    if bridge in (a, b) and a[0] == b[0] and b[1] == a[1] + 1)
        a, b = link
        wear = [{"segmentId": f"s:legacy:{a[0]},{a[1]}>{b[0]},{b[1]}",
                 "wearBasisPoints": 101}]
        before["pavementWear"] = wear
        game.load(before)
        before = game.save()
        game.call("inspect", *plant)
        feeder = page.get_by_test_id("primary-feeder-toggle")
        expect(feeder).to_have_text("Isolate primary feeder")
        feeder.press("Enter")
        isolated = game.save()
        assert isolated["isolatedPrimaryPowerPlantIds"] == [station["id"]]
        assert isolated["pavementWear"] == wear
        assert isolated["treasury"] == before["treasury"]

        game.call("inspect", *bridge)
        repair = page.get_by_test_id("resurface-bridge-span")
        expect(repair).to_have_text("Repair bridge span for $11")
        repair.press("Enter")
        repaired = game.save()
        assert repaired["isolatedPrimaryPowerPlantIds"] == [station["id"]]
        assert repaired["pavementWear"] == []
        assert repaired["treasury"]["balance"] == before["treasury"]["balance"] - 11
        assert repaired["roads"] == before["roads"]
        assert repaired["utilities"] == isolated["utilities"]

        page.get_by_test_id("undo").press("Enter")
        assert game.save() == isolated
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == before
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == isolated
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == repaired
        game.load(repaired)
        game.call("inspect", *plant)
        expect(feeder).to_have_text("Reconnect primary feeder")
        feeder.press("Enter")
        reconnected = game.save()
        assert "isolatedPrimaryPowerPlantIds" not in reconnected
        assert reconnected["pavementWear"] == []
        assert reconnected["treasury"] == repaired["treasury"]
        assert reconnected["roads"] == repaired["roads"]
    print(f"BLD06_UTL10_INDEPENDENT_PASS {width}x{height}")


if __name__ == "__main__":
    for viewport in ((1600, 1000), (1024, 650)):
        check(*viewport)
