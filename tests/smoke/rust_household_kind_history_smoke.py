"""HOU-03: opt-in actual observed household-type history and exact continuation."""
from playwright.sync_api import expect
from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        page = game.page
        tab = page.get_by_test_id("tab-housing")
        tab.click()
        setting = page.get_by_test_id("household-kind-history")
        expect(setting).to_have_value("off")
        game.step(50)
        before = game.save()
        assert "recordHouseholdKindHistory" not in before["residents"]
        assert all("byKind" not in item for item in before["residents"]["months"])
        setting.select_option("on")
        active = game.save()
        assert active["residents"]["recordHouseholdKindHistory"] is True
        assert active["residents"]["months"] == before["residents"]["months"]
        page.get_by_test_id("undo").click()
        assert game.save() == before
        page.get_by_test_id("redo").click()
        assert game.save() == active
        game.step(50)
        recorded = game.save()
        last = recorded["residents"]["months"][-1]
        by_kind = last["byKind"]
        assert len(by_kind) == len({row["kind"] for row in by_kind}) == 7
        assert last["households"] > 0
        for field in ("people", "households", "employed", "unemployed", "savings", "debt"):
            assert sum(row[field] for row in by_kind) == last[field]
        assert all("byKind" not in item for item in recorded["residents"]["months"][:-1])
        section = page.get_by_test_id("household-kind-months")
        expect(section).to_contain_text("Observed household types")
        section.locator("summary").first.click()
        expect(section).to_contain_text("families")
        game.load(recorded)
        assert game.save() == recorded
        if not setting.is_visible():
            tab.click()
        expect(setting).to_have_value("on")
        setting.select_option("off")
        off = game.save()
        assert "recordHouseholdKindHistory" not in off["residents"]
        assert off["residents"]["months"] == recorded["residents"]["months"]
        game.step(100)
        future = game.save()
        assert "byKind" not in future["residents"]["months"][-1]
        assert last in future["residents"]["months"]
        game.load(off)
        game.step(100)
        assert game.save() == future
        print(f"HOU03_KIND_HISTORY_PASS {width}x{height}: {last['people']} actual residents")


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
