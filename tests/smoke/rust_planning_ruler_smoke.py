"""A planning ruler measures the actual grid without changing the city."""

from playwright.sync_api import expect

from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height) as game:
        page = game.page
        game.open_plain(20, 16, seed=22303, funds=2_000_000)
        game.call("setSpeed", 0)
        saved = game.save()
        undo = page.get_by_test_id("undo")
        expect(undo).to_be_disabled()

        game.call("lookAt", 2, 3)
        game.call("inspect", 2, 3)
        panel = page.get_by_test_id("planning-ruler")
        summary = panel.locator("summary")
        expect(summary).to_be_visible(timeout=5_000)
        summary.focus()
        page.keyboard.press("Enter")
        start = panel.get_by_role("button", name="Set ruler start at selected cell")
        expect(start).to_be_visible()
        start.focus()
        page.keyboard.press("Space")
        expect(start).to_be_focused()
        expect(panel).to_contain_text("Start cell (2, 3)")
        expect(panel).to_contain_text("Straight-line distance: 0.0 m")
        expect(panel).to_contain_text("Footprint area: 900.0 m²")

        # Compare another cell with the live keyboard Inspect command.
        page.locator("#world").focus()
        page.keyboard.press("i")
        for _ in range(3):
            page.keyboard.press("Shift+ArrowRight")
        for _ in range(4):
            page.keyboard.press("Shift+ArrowDown")
        page.keyboard.press("Enter")
        assert game.state()["selected"] == {"x": 5, "y": 7}
        expect(panel).to_contain_text("Start cell (2, 3)")
        expect(panel).to_contain_text("Target cell (5, 7)")
        expect(panel).to_contain_text("Straight-line distance: 150.0 m")
        expect(panel).to_contain_text("Column span: 90.0 m")
        expect(panel).to_contain_text("Row span: 120.0 m")
        expect(panel).to_contain_text("Footprint: 4 × 5 cells")
        expect(panel).to_contain_text("Footprint area: 18000.0 m²")
        expect(panel).to_contain_text("Not a travel route or parcel area.")
        assert game.save() == saved
        expect(undo).to_be_disabled()

        # Set a new start with the pointer, then compare the old one.
        start.click()
        expect(panel).to_contain_text("Start cell (5, 7)")
        game.click_cell(2, 3)
        expect(panel).to_contain_text("Target cell (2, 3)")
        expect(panel).to_contain_text("Straight-line distance: 150.0 m")
        expect(panel).to_contain_text("Footprint area: 18000.0 m²")
        clear = panel.get_by_role("button", name="Clear ruler")
        clear.focus()
        page.keyboard.press("Enter")
        expect(summary).to_be_focused()
        summary.click()
        expect(panel).to_contain_text("Set a start cell")
        start.click()
        game.load(saved)
        game.call("inspect", 2, 3)
        summary.click()
        expect(panel).to_contain_text("Set a start cell")
        expect(panel.get_by_role("button", name="Clear ruler")).to_have_count(0)
        assert game.save() == saved
        expect(undo).to_be_disabled()


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
    print("RUST_PLANNING_RULER_SMOKE_PASS both viewports")
