"""Open and page the physical construction pipeline, without changing a saved city."""
from __future__ import annotations

import json

from playwright.sync_api import expect
from rust_game import ROOT, open_game

TOWNS = ROOT / "engine/prism/game/tests/saves/towns.jsonl"


def paused(name: str) -> dict:
    records = (json.loads(line) for line in TOWNS.read_text().splitlines())
    saved = next(row["save"] for row in records if row["name"] == name)
    saved["clock"]["speed"] = 0
    return saved


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.load(paused("builders 2"))
        page.get_by_test_id("tab-city").click()
        inspect = page.get_by_role("button", name="Inspect construction openings")
        report = page.get_by_test_id("commissioning-report")
        before = game.save()
        inspect.press("Enter")
        expect(report.get_by_role("heading")).to_be_focused()
        expect(report).to_contain_text("Sites under construction: 12")
        expect(report.locator("details")).to_have_count(8)
        expect(report.locator("summary").first).to_contain_text("(3, 8): 10 ticks")
        report.get_by_role("button", name="Next sites").press("Enter")
        expect(report).to_contain_text("Page 2 of 2")
        expect(report.locator("details")).to_have_count(4)
        assert game.save() == before
        game.load(paused("builders 1"))
        expect(report).to_be_empty()
        inspect.click()
        detail = report.locator('[data-site-cell="20"]')
        detail.locator("summary").press("Enter")
        expect(detail.get_by_text("Financing milestone:", exact=False)).to_be_visible()
        expect(detail).to_contain_text("Physical opening: tick 115")
        expect(detail).to_contain_text("Financing milestone: tick 50")
        expect(detail).to_contain_text("Heavy works")
        game.call("inspect", 0, 2)
        control = page.get_by_test_id("site-commissioning-toggle")
        expect(control).to_have_text("Require commissioning inspection")
        old = game.save()
        control.press("Enter")
        expect(control).to_be_disabled()
        held = game.save()
        def site(save):
            return next(b for b in save["buildings"]["items"] if (b["x"], b["y"]) == (0, 2))
        assert site(held)["commissioningRequired"] is True
        assert held["treasury"] == old["treasury"]
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == old
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == held
        game.load(held)
        game.call("step", 115)
        actual = game.save()
        assert site(actual)["status"] == "construction"
        assert site(actual)["commissioningRequired"] is True
        game.call("inspect", 0, 2)
        expect(control).to_have_text("Clear commissioning inspection")
        expect(control).to_be_enabled()
        control.press("Enter")
        cleared = game.save()
        assert "commissioningRequired" not in site(cleared)
        game.call("step", 1)
        assert site(game.save())["status"] == "occupied"
    print(f"BLD05_CONSTRUCTION_OPENINGS_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
