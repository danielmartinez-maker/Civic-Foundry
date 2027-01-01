"""Player-authored notes use the actual city chronicle and named whole-city checkpoints."""

from playwright.sync_api import expect

from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        page = game.page
        chronicle = page.get_by_test_id("chronicle")
        history = page.get_by_role("button", name="Action history", exact=True)
        dialog = page.get_by_role("dialog", name="Action history")

        def show_chronicle():
            if not chronicle.is_visible():
                page.get_by_test_id("tab-city").click()
            expect(chronicle).to_be_visible()

        def restore(direction):
            history.click()
            expect(dialog).to_be_visible()
            entry = dialog.locator(f'[data-do="history-{direction}:1"]')
            expect(entry).to_contain_text(f"{direction.title()} through Note in the chronicle")
            entry.click()
            expect(dialog).to_be_hidden()
            show_chronicle()

        show_chronicle()
        game.step(1)
        base = game.save()
        assert not base["chronicle"].get("notes")
        note = "We built <this> town."
        page.get_by_test_id("note").fill(note)
        page.get_by_test_id("write-note").click()
        expect(chronicle.locator("q")).to_have_text(note)
        written = game.save()
        assert written["chronicle"]["notes"] == [{"tick": base["clock"]["tick"], "text": note}]
        assert written["treasury"] == base["treasury"]

        game.step(1)
        before_delete = game.save()
        chronicle.get_by_role("button", name=f"Take out the note: {note}").click()
        expect(chronicle.locator("q")).to_have_count(0)
        deleted = game.save()
        assert not deleted["chronicle"].get("notes")
        assert deleted["treasury"] == before_delete["treasury"]

        history.click()
        expect(dialog).to_be_visible()
        expect(dialog.locator('[data-do="history-undo:1"]')).to_contain_text(
            "Undo through Note in the chronicle"
        )
        dialog.get_by_role("button", name="Close", exact=True).click()
        expect(dialog).to_be_hidden()
        assert game.save() == deleted

        restore("undo")
        assert game.save() == before_delete, "the actual removed note or clock was not restored"
        expect(chronicle.locator("q")).to_have_text(note)
        restore("undo")
        assert game.save() == base
        expect(chronicle.locator("q")).to_have_count(0)

        restore("redo")
        assert game.save() == before_delete
        expect(chronicle.locator("q")).to_have_text(note)
        restore("redo")
        assert game.save() == deleted, "redo omitted the actual chronicle removal"
        expect(chronicle.locator("q")).to_have_count(0)

        game.load(before_delete)
        assert game.save() == before_delete
        show_chronicle()
        expect(chronicle.locator("q")).to_have_text(note)
        game.step(50)
        future = game.save()
        game.load(before_delete)
        game.step(50)
        assert game.save() == future
        print(f"UX_HIS_CHRONICLE_HISTORY_PASS {width}x{height}: real note write/delete, exact named undo/redo and replay", flush=True)


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
