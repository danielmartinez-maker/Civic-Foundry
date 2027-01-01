"""Verify the live contractor calendar on a packaged game at two viewport sizes."""
from __future__ import annotations

import json

from playwright.sync_api import expect
from rust_game import ROOT, open_game

TOWNS = ROOT / "engine/prism/game/tests/saves/towns.jsonl"


def fixture() -> dict:
    records = (json.loads(line) for line in TOWNS.read_text().splitlines())
    save = next(row["save"] for row in records if row["name"] == "builders 1")
    save["clock"]["speed"] = 0
    return save


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.load(fixture())
        before = game.save()
        housing = page.get_by_test_id("tab-housing")
        housing.click()
        report = page.get_by_test_id("contractor-dispatch")
        summary = report.locator("summary")
        summary.press("Enter")
        expect(summary).to_be_focused()
        expect(report).to_contain_text("5 free crews citywide; 2 at the largest available contractor")
        expect(report.get_by_test_id("crew-release-heavy_works")).to_contain_text("6 crews at tick 50")
        expect(report.get_by_test_id("crew-fit-2")).to_contain_text("Now · Metro construction")
        expect(report.get_by_test_id("crew-fit-4")).to_contain_text("Tick 11 · Corner builders")
        expect(report.get_by_test_id("crew-fit-4")).to_contain_text("split across contractors")
        expect(report.get_by_test_id("crew-fit-6")).to_contain_text("Tick 13 · Metro construction")
        expect(report.get_by_test_id("crew-fit-8")).to_contain_text("Tick 50 · Heavy works")
        assert game.save() == before
        text = report.inner_text()
        game.load(before)
        if housing.get_attribute("aria-expanded") != "true":
            housing.click()
        if report.get_attribute("open") is None:
            summary.press("Enter")
        expect(report).to_have_text(text, use_inner_text=True)
        assert report.inner_text() == text
        assert game.save() == before
        game.use("bulldoze", (0, 2))
        game.settle()
        expect(report).to_contain_text("11 free crews citywide; 8 at the largest available contractor")
        expect(report.get_by_test_id("crew-fit-8")).to_contain_text("Now · Heavy works")
        summary.press("Enter")
        assert report.get_attribute("open") is None
        content = report.locator("[data-crew-dispatch-content]")
        snapshot = content.inner_html()
        game.step(1)
        assert content.inner_html() == snapshot
        summary.press("Enter")
        expect(report).to_contain_text("At tick 1.")
        expect(report.get_by_test_id("crew-fit-8")).to_contain_text("Now · Heavy works")
        print(f"BLD01_CREW_DISPATCH_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
