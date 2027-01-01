"""Restore an earned public patent and its exact fee through named History checkpoints."""

from playwright.sync_api import expect

from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        college = (50, 40)
        game.use("college", college)
        game.call("inspect", *college)
        page = game.page
        form = page.locator("#inspector-content").get_by_test_id("research-patents")
        button = form.get_by_role("button", name="File research patent")
        heading = form.get_by_role("heading", name="Research patents")
        history = page.get_by_role("button", name="Action history", exact=True)
        dialog = page.get_by_role("dialog", name="Action history")
        expect(button).to_have_count(0)
        page.get_by_test_id("research-effort").select_option("Leading")
        page.get_by_test_id("research-fund").click()

        # The accepted patent smoke uses this same prior-earned research fixture.
        # Cross the publication threshold in actual simulation before filing.
        draft = game.save()
        assert draft["research"] == {"effort": "leading", "knowledge": 0}
        draft["research"]["knowledge"] = 0.24
        game.load(draft)
        game.call("inspect", *college)
        expect(button).to_have_count(0)
        game.step(50)
        before = game.save()
        assert before["research"]["knowledge"] >= 0.25
        assert "patents" not in before["research"]
        expect(button).to_be_visible()
        button.focus()
        page.keyboard.press("Enter")
        expect(heading).to_be_focused()
        expect(form).to_contain_text("Workshop methods")
        expect(form).to_contain_text("5% retained")
        after = game.save()
        assert after["research"]["patents"] == [before["clock"]["tick"], None, None]
        assert after["research"]["knowledge"] == before["research"]["knowledge"]
        assert after["treasury"]["balance"] == before["treasury"]["balance"] - 1500
        assert after["treasury"]["transactions"][-1]["reason"] == "Research patent filing"

        history.click()
        expect(dialog).to_be_visible()
        expect(dialog.get_by_role("button", name="Undo through Research patent filing", exact=False)).to_be_visible()
        dialog.get_by_role("button", name="Close", exact=True).click()
        expect(dialog).to_be_hidden()
        assert game.save() == after
        expect(history).to_be_focused()

        def restore(label):
            history.click()
            expect(dialog).to_be_visible()
            dialog.get_by_role("button", name=label, exact=False).click()
            expect(dialog).to_be_hidden()

        restore("Undo through Research patent filing")
        assert game.save() == before, "the fee or patent register was not restored exactly"
        game.call("inspect", *college)
        expect(button).to_be_visible()
        expect(form.get_by_test_id("research-patent-record")).to_have_count(0)

        restore("Redo through Research patent filing")
        assert game.save() == after
        game.call("inspect", *college)
        expect(form).to_contain_text("5% retained")
        expect(form).to_contain_text("Workshop methods")
        expect(form.get_by_test_id("research-patent-record")).to_have_count(1)

        game.load(after)
        assert game.save() == after
        game.call("inspect", *college)
        expect(form).to_contain_text("5% retained")
        game.step(50)
        continued = game.save()
        game.load(after)
        game.step(50)
        assert game.save() == continued
        assert not game.errors, game.errors
        print(f"UX_EDU_PATENT_HISTORY_PASS {width}x{height}: $1500 filing, named checkpoints, exact save/replay", flush=True)


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
