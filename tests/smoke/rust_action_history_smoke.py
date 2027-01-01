"""Select exact undo and redo checkpoints without changing the city while browsing."""

from playwright.sync_api import expect

from rust_game import open_game
from readable import low_contrast, out_of_reach


def check(width: int, height: int) -> None:
    with open_game(width, height) as game:
        page = game.page
        game.open_plain(20, 16, seed=80202, funds=2_000_000)
        game.call("setSpeed", 0)
        button = page.get_by_role("button", name="Action history", exact=True)
        dialog = page.get_by_role("dialog", name="Action history")
        before = game.save()
        game.use("zone-residential", (4, 5))
        game.step(60)
        after_one = game.save()
        game.use("zone-commercial", (5, 5))
        game.use("zone-industrial", (6, 5))
        after_all = game.save()
        assert before != after_one != after_all
        camera = game.on_page(9, 8)

        button.focus(timeout=5_000)
        page.keyboard.press("Enter")
        expect(dialog).to_be_visible()
        expect(dialog.get_by_role("button", name="Close", exact=True)).to_be_focused()
        expect(dialog.get_by_role("button", name="Undo through Residential zone")).to_contain_text(
            "Discard 1.2 months of play"
        )
        expect(dialog.get_by_role("button", name="Undo through", exact=False)).to_have_count(3)
        page.keyboard.press("Control+z")
        assert game.save() == after_all, "browsing or modal shortcuts changed the city"
        page.keyboard.press("Escape")
        expect(dialog).to_be_hidden()
        expect(button).to_be_focused()

        page.keyboard.press("Space")
        oldest = dialog.get_by_role("button", name="Undo through Residential zone")
        oldest.focus()
        page.keyboard.press("Space")
        expect(dialog).to_be_hidden()
        expect(button).to_be_focused()
        assert game.save() == before
        assert game.on_page(9, 8) == camera, "the map moved"
        assert game.state()["speed"] == 0, "keyboard activation resumed the city"

        button.click()
        expect(dialog.get_by_role("button", name="Redo through", exact=False)).to_have_count(3)
        dialog.get_by_role("button", name="Redo through Residential zone").click()
        assert game.save() == after_one
        button.click()
        dialog.get_by_role("button", name="Redo through Industrial zone").click()
        assert game.save() == after_all
        game.load(after_all)
        size = page.get_by_role("combobox", name="Text size", exact=True)
        size.select_option(label="150%")
        expect(size).to_have_value("150")
        root = page.locator("html")
        expect(root).to_have_attribute("style", "--size: 1.5;")
        button.click()
        box = dialog.bounding_box()
        assert box and box["x"] >= 0 and box["y"] >= 0
        assert box["x"] + box["width"] <= width and box["y"] + box["height"] <= height
        expect(dialog).to_contain_text("No undoable edits")
        expect(dialog).to_contain_text("No redoable edits")
        dialog.get_by_role("button", name="Close", exact=True).click()
        expect(dialog).to_be_hidden()
        expect(button).to_be_focused()
        assert game.save() == after_all, "closing history changed the city"


def check_toolbar() -> None:
    """The added history button must not cover the navigation rail at readable sizes."""
    with open_game(1100, 700, start="play-living") as game:
        page = game.page
        page.emulate_media(reduced_motion="reduce")
        game.call("setSpeed", 0)
        size = page.get_by_test_id("text-size")
        root = page.locator("html")
        page.get_by_test_id("contrast").select_option("strong")
        for percent in ("100", "115", "130", "150"):
            size.select_option(percent)
            expect(root).to_have_attribute("style", f"--size: {int(percent) / 100:g};")
            page.get_by_role("button", name="Services", exact=True).click()
            history = page.get_by_role("button", name="Action history", exact=True)
            expect(history).to_be_visible()
            expect(page.get_by_test_id("tab-search")).to_be_visible()
            lost, faint = out_of_reach(page), low_contrast(page, 7, 4.5)
            assert not lost, f"Services at {percent}% with strong contrast: {lost}"
            assert not faint, f"Services at {percent}% with strong contrast: {faint}"
            history.click()
            dialog = page.get_by_role("dialog", name="Action history")
            expect(dialog).to_be_visible()
            page.keyboard.press("Escape")
            expect(dialog).to_be_hidden()
            expect(history).to_be_focused()


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
    check_toolbar()
    print("RUST_ACTION_HISTORY_SMOKE_PASS", "both viewports and responsive toolbar")
