"""Use the played stormwater detention comparison without changing city saves."""
from __future__ import annotations

from playwright.sync_api import expect
from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        section = page.get_by_test_id("storm-detention-toggle")
        section.press("Enter", timeout=2_000)
        form = page.get_by_role("form", name="Stormwater detention comparison")
        result = page.get_by_test_id("storm-detention-result")
        go = form.get_by_role("button", name="Compare detention")
        expect(form).to_be_visible()
        saved = game.save()
        game.call("inspect", 0, 0)
        form.get_by_role("button", name="Use inspected tile").press("Enter")
        expect(result).to_contain_text("Tile selected")
        expect(form.get_by_label("Tile X")).to_have_value("0")
        expect(form.get_by_label("Tile Y")).to_have_value("0")

        form.get_by_label("Rainfall (mm)").fill("300")
        form.get_by_label("Duration (hours)").fill("1")
        form.get_by_label("Storage capacity (m³)").fill("100")
        go.press("Enter")
        expect(result).to_contain_text("Contributing land: 900 m². Runoff arriving at inlet: 266.4 m³.")
        expect(result).to_contain_text("Captured: 100.0 m³. Storage unused: 0.0 m³. Runoff bypassing the basin: 166.4 m³.")
        expect(result).to_contain_text("Outlet (0, 0), map edge: 266.4 → 166.4 m³ reaching it.")
        expect(result).to_contain_text("No basin is built")

        form.get_by_label("Rainfall (mm)").fill("0")
        expect(result).to_contain_text("Run the comparison again")
        go.press("Enter")
        expect(result).to_contain_text("Captured: 0.0 m³")
        form.get_by_label("Tile X").fill("999999")
        go.press("Enter")
        expect(result).to_contain_text("outside the current map")
        # Both read-only storm reports belong to the current city. Directly loading
        # a save and starting another city must clear them, just as opening a file does.
        page.get_by_text("Storm surface impact", exact=True).press("Enter")
        surface = page.get_by_role("form", name="Storm impact comparison")
        surface_result = page.get_by_test_id("storm-surface-result")
        surface.get_by_role("button", name="Compare surfaces").press("Enter")
        expect(surface_result).to_contain_text("Modeled flood depth")
        assert game.save() == saved

        game.load(saved)
        expect(result).to_contain_text("Run a new comparison after loading")
        expect(surface_result).to_contain_text("Run a new comparison after loading")
        form.get_by_label("Tile X").fill("0")
        go.press("Enter")
        expect(result).to_contain_text("Captured: 0.0 m³")
        surface.get_by_role("button", name="Compare surfaces").press("Enter")
        expect(surface_result).to_contain_text("Modeled flood depth")
        game.open_plain(40, 24, seed=6060, funds=2_000_000)
        expect(result).to_contain_text("Run a new comparison after loading")
        expect(surface_result).to_contain_text("Run a new comparison after loading")
    print(f"UTL01_DETENTION_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
