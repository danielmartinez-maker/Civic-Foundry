"""LAW-05: run a real criminal docket through month end in the packaged City panel."""
from playwright.sync_api import expect

from rust_game import open_game


def run(width, height):
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        page = game.page
        field = page.get_by_test_id("court-bench")
        tab = page.get_by_test_id("tab-city")
        if not field.is_visible():
            tab.click()
        expect(field).to_have_value("direct")
        field.select_option("two")
        expect(page.get_by_test_id("court-status")).to_contain_text("8 hearings")
        seed = game.save()
        assert seed["justice"]["court"]["bench"] == "two"
        seed["justice"]["court"]["waiting"] = [12, 12]
        game.load(seed)
        game.step(50 - seed["clock"]["tick"] % 50)
        first = game.save()
        assert first["justice"]["court"]["waiting"] == [4, 4]
        assert first["justice"]["held"] == first["justice"]["trained"] == 4
        game.load(first)
        if not field.is_visible():
            tab.click()
        field.select_option("direct")
        expect(page.get_by_test_id("court-status")).to_contain_text("until the docket clears")
        game.step(50)
        assert "court" not in game.save()["justice"]


if __name__ == "__main__":
    run(1600, 1000)
    run(1024, 650)
    print("RUST_COURT_BENCH_PASS")
