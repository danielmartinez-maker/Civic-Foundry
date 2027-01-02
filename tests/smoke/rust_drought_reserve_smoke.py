"""UTL-03: actual mapped-source drought reserve, forecasts, payment-free choice and replay."""

import re

from playwright.sync_api import Error, expect
from rust_game import open_game


def amount(row) -> int:
    return int(re.search(r"([\d,]+) /", row.inner_text())[1].replace(",", ""))


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-valley") as game:
        page = game.page
        game.call("setSpeed", 0)
        # Real facilities beside the actual starter arterial, crossing the river.
        # Only legal dry sites succeed; no source or water stock is invented.
        cells = []
        for y in range(34, 57):
            for x in (44, 46):
                try:
                    game.use("water", (x, y))
                except Error as error:
                    assert "unbuildable terrain" in str(error), error
                else:
                    cells.append((x, y))
        assert len(cells) >= 2

        page.get_by_test_id("tab-city").click()
        policy = page.get_by_test_id("drought-source-reserve")
        drought = page.get_by_test_id("drought")
        usual = drought.locator(".economy-row").first
        worst = drought.locator(".economy-row").nth(1)
        expect(policy).to_have_value("off")
        before = game.save()
        assert "droughtSourceReserve" not in before
        baseline = (amount(usual), amount(worst))
        policy.select_option("reserve")
        expect(drought).to_contain_text("The forecasts include the drought source reserve")
        assert amount(usual) == baseline[0]
        assert amount(worst) < baseline[1], (baseline, amount(worst))
        enabled = game.save()
        assert enabled["droughtSourceReserve"] is True
        assert enabled["treasury"] == before["treasury"]
        assert enabled["waterSupply"] == before["waterSupply"]
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == before
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == enabled
        game.load(enabled)
        if not policy.is_visible():
            page.get_by_test_id("tab-city").click()
        expect(policy).to_have_value("reserve")

        # The shipped valley seed 7305 has a usual-difficulty drought starting
        # at tick 3325. Move only the fixture clock to that real dry period.
        # The game's own visible drought status must confirm the fixture.
        dry = game.save()
        dry["clock"]["tick"] = 3330
        dry["difficulty"] = "usual"
        game.load(dry)
        if not policy.is_visible():
            page.get_by_test_id("tab-city").click()
        expect(drought.locator('[role="status"]')).to_contain_text("Drought for another")
        active = amount(usual)
        policy.select_option("off")
        assert amount(usual) > active
        policy.select_option("reserve")
        assert amount(usual) == active
        game.step(10)
        inspector = page.locator("#inspector-content")
        reads = []
        for cell in cells:
            game.call("inspect", *cell)
            text = inspector.inner_text()
            if "source units withheld once" in text:
                reads.append(text)
        assert reads, "expected an actual mapped source reserve in a committed utility pass"
        print(f"UTL03_DROUGHT_RESERVE_PASS {width}x{height}: {baseline[1]} worst, {active} active")


if __name__ == "__main__":
    for viewport in ((1600, 1000), (1024, 650)):
        check(*viewport)
