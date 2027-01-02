"""UTL-10-PRIMARY: interrupt and reconnect actual independent power feeders."""

import re

from playwright.sync_api import expect
from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height) as game:
        page = game.page
        game.open_plain(24, 16, seed=42, funds=2_000_000)
        game.use("road-local", (2, 5), (12, 5))
        game.use("road-local", (2, 7), (12, 7))
        plant, primary_load, alternate_load = (5, 6), (5, 4), (5, 8)
        game.use("power", plant)
        game.use("service-fire", primary_load)
        game.use("service-fire", alternate_load)
        game.step(50)
        inspector = page.locator("#inspector-content")

        def service(cell):
            game.call("inspect", *cell)
            text = inspector.inner_text()
            power = re.search(r"Power service: (\d+)%", text)
            assert power, text
            return int(power[1])

        def readings():
            return service(primary_load), service(alternate_load)

        normal = readings()
        assert all(power > 0 for power in normal), normal
        game.call("inspect", *plant)
        primary = page.get_by_test_id("primary-feeder-toggle")
        alternate = page.get_by_test_id("alternate-feeder-toggle")
        expect(primary).to_have_text("Isolate primary feeder")
        expect(alternate).to_have_text("Isolate alternate export")
        before = game.save()
        assert "isolatedPrimaryPowerPlantIds" not in before
        station = next(it for it in before["utilities"]["facilities"] if (it["x"], it["y"]) == plant)
        primary.press("Enter")
        expect(primary).to_have_text("Reconnect primary feeder")
        expect(primary).to_be_focused()
        isolated = game.save()
        assert isolated["isolatedPrimaryPowerPlantIds"] == [station["id"]]
        assert isolated["treasury"] == before["treasury"]
        assert isolated["roads"] == before["roads"]
        assert isolated["isolatedAlternatePowerPlantIds"] == before["isolatedAlternatePowerPlantIds"]
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == before
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == isolated
        game.load(isolated)
        game.call("inspect", *plant)
        expect(primary).to_have_text("Reconnect primary feeder")
        game.step(50)
        transferred = readings()
        assert transferred[0] == 0 and transferred[1] > 0, transferred

        game.call("inspect", *plant)
        expect(inspector).to_contain_text("Additional alternate feeder exports")
        alternate.press("Enter")
        expect(alternate).to_have_text("Reconnect alternate export")
        game.step(50)
        assert readings() == (0, 0)
        game.call("inspect", *plant)
        expect(inspector).to_contain_text("Primary feeder isolated; no usable alternate feeder")
        primary.press("Enter")
        expect(primary).to_have_text("Isolate primary feeder")
        assert "isolatedPrimaryPowerPlantIds" not in game.save()
        game.step(50)
        primary_only = readings()
        assert primary_only[0] > 0 and primary_only[1] == 0, primary_only

        game.call("inspect", *plant)
        alternate.press("Enter")
        game.step(50)
        restored = readings()
        assert all(power > 0 for power in restored), restored
        print(f"UTL10_PRIMARY_PASS {width}x{height}: {normal} then {transferred}, both off, {primary_only}, restored {restored}")


if __name__ == "__main__":
    for viewport in ((1600, 1000), (1024, 650)):
        check(*viewport)
