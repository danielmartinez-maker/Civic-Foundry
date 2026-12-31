"""UTL-05: meter treated water and compare real tank levels in the packaged game."""
import re

from playwright.sync_api import expect

from rust_game import open_game


def run(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        seed = game.save()
        assert "waterReuse" not in seed
        # Same working city and existing water plant for both policies. Empty tanks
        # and a valid waiting queue make a single pass visible, not just a saved switch.
        for row in seed["waterSupply"]["facilities"]:
            row["storageUnits"] = 0
        for row in seed["wastewater"]["facilities"]:
            row["pendingUnits"] = 61
        assert seed["waterSupply"]["facilities"]
        steps = 10 - seed["clock"]["tick"] % 10
        game.load(seed)
        game.step(steps)
        dry = game.save()
        game.load(seed)
        budget = page.get_by_test_id("tab-budget")
        field = page.get_by_label("Treated wastewater")
        if not field.is_visible():
            budget.click()
        expect(field).to_have_value("discharge")
        field.select_option("reclaim")
        expect(page.locator("#notification")).to_contain_text("reclaim")
        game.step(steps)
        saved = game.save()
        assert saved["waterReuse"] is True and saved["saveFormat"] == 2
        def held(save):
            return sum(row["storageUnits"] for row in save["waterSupply"]["facilities"])
        recovered = held(saved) - held(dry)
        assert recovered > 0 and saved["wastewater"] == dry["wastewater"], recovered
        reading = page.get_by_test_id("reuse-reading").inner_text()
        m = re.search(r"(\d+) units treated, (\d+) returned to tanks, (\d+) discharged", reading)
        assert m and int(m[2]) == recovered and int(m[1]) == int(m[2])+int(m[3]), reading
        game.load(saved)
        if not field.is_visible():
            budget.click()
        expect(field).to_have_value("reclaim")
        field.select_option("discharge")
        after = game.save()
        assert "waterReuse" not in after and held(after) == held(saved)
        print(f"{width}x{height}: {reading}")


if __name__ == "__main__":
    run(1600, 1000)
    run(1024, 650)
    print("RUST_WATER_REUSE_PASS")
