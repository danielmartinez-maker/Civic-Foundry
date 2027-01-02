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
        budget_exhausted = False
        for y in range(34, 57):
            for x in (44, 46):
                try:
                    game.use("water", (x, y))
                except Error as error:
                    if "insufficient funds" in str(error):
                        assert len(cells) >= 2, error
                        budget_exhausted = True
                        break
                    assert "unbuildable terrain" in str(error), error
                else:
                    cells.append((x, y))
            if budget_exhausted:
                break
        assert len(cells) >= 2
        print(f"Actual legal waterworks: {len(cells)}, sites={cells}, budget exhausted={budget_exhausted}")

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
        producing_shared = []
        for cell in cells:
            game.call("inspect", *cell)
            text = inspector.inner_text()
            if "source units withheld once" in text:
                reads.append(text)
                mapped = re.search(r"Mapped (?:lake|river|channel) intake at tick (\d+): (\d+) / (\d+) units used · (\d+) connected pumps? · (\d+) unused", text)
                produced = re.search(r"This pump produced (\d+) units", text)
                reserved = re.search(r"(\d+) source units withheld once", text)
                assert mapped and reserved, text
                tick, used, cap, pumps, unused = map(int, mapped.groups())
                withheld = int(reserved[1])
                assert used <= cap and unused == cap - used and withheld > 0
                actual = int(produced[1]) if produced else 0
                assert actual <= used
                print(f"Mapped reserve {cell}: tick={tick}, produced={actual}, used={used}/{cap}, pumps={pumps}, reserved={withheld}")
                if pumps >= 2 and actual > 0:
                    producing_shared.append(cell)
        assert reads, "expected an actual mapped source reserve in a committed utility pass"
        assert len(producing_shared) >= 2, f"expected real positive production from two pumps sharing mapped surface intakes: {producing_shared}"
        print(f"UTL03_DROUGHT_RESERVE_PASS {width}x{height}: {baseline[1]} worst, {active} active")


if __name__ == "__main__":
    for viewport in ((1600, 1000), (1024, 650)):
        check(*viewport)
