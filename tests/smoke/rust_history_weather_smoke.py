"""A real paved-tile history restore must invalidate read-only storm snapshots."""

from playwright.sync_api import expect
from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height) as game:
        game.open_plain(24, 24, seed=1, funds=5_000_000)
        game.call("setSpeed", 0)
        page = game.page
        tab = page.get_by_test_id("tab-city")
        section = page.get_by_test_id("storm-detention-toggle")
        form = page.get_by_role("form", name="Stormwater detention comparison")
        result = page.get_by_test_id("storm-detention-result")
        surface_section = page.get_by_text("Storm surface impact", exact=True)
        surface = page.get_by_role("form", name="Storm impact comparison")
        surface_result = page.get_by_test_id("storm-surface-result")
        history = page.get_by_role("button", name="Action history", exact=True)
        dialog = page.get_by_role("dialog", name="Action history")

        def show_reports():
            if not page.locator("#dock-city").is_visible():
                tab.click()
            if not form.is_visible():
                section.press("Enter")
            if not surface.is_visible():
                surface_section.press("Enter")
            expect(form).to_be_visible()
            expect(surface).to_be_visible()

        def compare():
            show_reports()
            for fields in (form, surface):
                fields.get_by_label("Tile X").fill("6")
                fields.get_by_label("Tile Y").fill("10")
            form.get_by_label("Rainfall (mm)").fill("300")
            form.get_by_label("Duration (hours)").fill("1")
            form.get_by_label("Storage capacity (m³)").fill("100")
            form.get_by_role("button", name="Compare detention").press("Enter")
            surface.get_by_role("button", name="Compare surfaces").press("Enter")
            expect(surface_result).to_contain_text("Modeled flood depth")
            return result.inner_text(), surface_result.inner_text()

        baseline = game.save()
        untouched = compare()
        expect(result).to_contain_text("No basin is built")
        assert game.save() == baseline

        # This exact dry map and road line are used by the existing map smoke.
        # Paving the inlet changes whether a proposed detention basin is valid.
        game.use("road-local", (4, 10), (14, 10))
        paved = game.save()
        assert paved != baseline
        assert (6, 10) in {(it["x"], it["y"]) for it in paved["roads"]["cells"]}
        sealed = compare()
        expect(result).to_contain_text("Choose a tile away from roads and occupied buildings.")
        assert sealed[0] != untouched[0]
        assert game.save() == paved

        # Merely opening and cancelling a history picker is not a restoration.
        history.click()
        expect(dialog).to_be_visible()
        page.keyboard.press("Escape")
        expect(dialog).to_be_hidden()
        assert game.save() == paved
        assert (result.inner_text(), surface_result.inner_text()) == sealed

        # Restore the actual pre-pavement checkpoint using the History picker.
        history.click()
        undo = dialog.locator('[data-do="history-undo:1"]')
        expect(undo).to_have_count(1)
        undo.click()
        expect(dialog).to_be_hidden()
        assert game.save() == baseline
        for snapshot in (result, surface_result):
            expect(snapshot).to_contain_text("Run a new comparison after restoring a checkpoint.")
        assert compare() == untouched
        assert game.save() == baseline

        # The original one-step Redo command shares the same restoration path.
        page.get_by_test_id("redo").click()
        assert game.save() == paved
        for snapshot in (result, surface_result):
            expect(snapshot).to_contain_text("Run a new comparison after restoring a checkpoint.")
        assert compare() == sealed
        assert game.save() == paved
        print(f"UX_UTL_WEATHER_HISTORY_PASS {width}x{height}: real paved inlet, both snapshots", flush=True)


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
