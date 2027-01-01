"""Exercise complete work closure, refusal, replay and expiry on real roads."""
from __future__ import annotations

from playwright.sync_api import expect
from rust_game import open_game


def active_works(save: dict) -> list[dict]:
    return [
        record for record in save["transportation3R"]["incidents"]["incidents"]
        if record["id"].startswith("road-works:")
        and record["startTick"] <= save["clock"]["tick"] < record["endTick"]
    ]


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        game.open_plain(40, 24, seed=6060, funds=100_000)
        for start, end in (
            ((6, 6), (9, 6)), ((9, 6), (9, 9)),
            ((9, 9), (6, 9)), ((6, 9), (6, 6)), ((5, 6), (6, 6)),
        ):
            game.use("road-local", start, end)
        game.settle()
        page = game.page
        game.call("inspect", 6, 6)
        works = page.get_by_test_id("road-work-zones")
        works.get_by_label("Work zone duration").select_option("10")
        notice = page.locator("#notification")
        before = game.save()
        refusal = works.get_by_role("button", name="Start complete closure toward (5, 6)")
        refusal.press("Enter")
        expect(notice).to_contain_text("known physical alternate road path")
        expect(refusal).to_be_focused()
        assert game.save() == before
        preview = works.get_by_role("button", name="Preview closure toward (7, 6)")
        preview.click()
        expect(works).to_contain_text("alternate path")
        assert game.save() == before
        start = works.get_by_role("button", name="Start complete closure toward (7, 6)")
        start.press("Enter")
        expect(notice).to_contain_text("Complete construction closure started.")
        expect(works).to_contain_text("completely closed until tick")
        expect(works.get_by_role("button", name="Clear work toward (7, 6)")).to_be_focused()
        closed = game.save()
        records = active_works(closed)
        assert len(records) == 1 and records[0]["capacityMultiplier"] == 0, records
        record = records[0]
        assert record["endTick"] - record["startTick"] == 10
        routing = closed["transportation3R"]["dynamicRouting"]["state"]
        assert len(routing["blockedCarriagewayIds"]) == 2
        assert closed["treasury"] == before["treasury"]
        undo, redo = page.get_by_test_id("undo"), page.get_by_test_id("redo")
        undo.click()
        assert game.save() == before
        redo.click()
        assert game.save() == closed
        game.load(closed)
        game.call("inspect", 6, 6)
        expect(works).to_contain_text("completely closed until tick")
        assert game.save() == closed
        works.get_by_role("button", name="Clear work toward (7, 6)").click()
        expect(notice).to_contain_text("Temporary work zone cleared.")
        assert not active_works(game.save())
        game.load(closed)
        game.call("inspect", 6, 6)
        # Use ordinary gameplay ticks; the test-only bulk step hook does not run
        # the tick-following Inspector notifications.
        game.call("setSpeed", 4)
        try:
            expect(works).not_to_contain_text("completely closed until tick", timeout=30_000)
        finally:
            game.call("setSpeed", 0)
        assert game.save()["clock"]["tick"] >= record["endTick"]
        assert not active_works(game.save())
        assert not game.save()["transportation3R"]["dynamicRouting"]["state"]["blockedCarriagewayIds"]
        print(f"BLD02_COMPLETE_CLOSURE_PASS {width}x{height}: both directions, refusal, undo/redo, reload, clear, expiry")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
