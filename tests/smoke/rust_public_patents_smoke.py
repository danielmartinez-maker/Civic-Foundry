"""EDU-03: earned research, paid disclosure, exact journal and closure in a real game."""
from playwright.sync_api import expect

from rust_game import open_game


def run(game) -> None:
    page = game.page
    game.call("setSpeed", 0)
    college = (50, 40)
    game.use("college", college)
    game.call("inspect", *college)
    form = page.locator("#inspector-content").get_by_test_id("research-patents")
    button = form.get_by_role("button", name="File research patent")
    expect(form).to_contain_text("25% knowledge")
    expect(button).to_have_count(0)
    assert "research" not in game.save()
    page.get_by_test_id("research-effort").select_option("Leading")
    page.get_by_test_id("research-fund").click()
    start = game.save()
    assert start["research"] == {"effort": "leading", "knowledge": 0}
    # This fixture represents prior research, just below the first milestone.
    start["research"]["knowledge"] = 0.24
    game.load(start)
    game.call("inspect", *college)
    expect(button).to_have_count(0)
    game.step(50)
    before = game.save()
    assert before["research"]["knowledge"] >= 0.25
    assert "patents" not in before["research"]
    expect(button).to_be_visible()
    expect(form).to_contain_text("$1,500")
    button.focus()
    page.keyboard.press("Enter")
    expect(form).to_contain_text("Workshop methods")
    expect(form).to_contain_text("Active patent")
    expect(form).to_contain_text("5% retained")
    expect(form.get_by_role("heading", name="Research patents")).to_be_focused()
    expect(button).to_have_count(0)
    after = game.save()
    assert after["clock"] == before["clock"]
    assert after["research"]["knowledge"] == before["research"]["knowledge"]
    assert after["research"]["patents"] == [before["clock"]["tick"], None, None]
    assert after["treasury"]["balance"] == before["treasury"]["balance"] - 1500
    posting = after["treasury"]["transactions"][-1]
    assert posting["amount"] == -1500
    assert posting["reason"] == "Research patent filing"
    page.get_by_test_id("undo").click()
    assert game.save() == before
    page.get_by_test_id("redo").click()
    assert game.save() == after
    game.load(after)
    assert game.save() == after
    game.call("inspect", *college)
    expect(form).to_contain_text("5% retained")
    game.use("bulldoze", college)
    closed = game.save()
    assert "effort" not in closed["research"]
    assert closed["research"]["patents"] == after["research"]["patents"]
    page.get_by_test_id("tab-economy").click()
    register = page.locator("#dock-economy").get_by_test_id("research-patent-register")
    expect(register).to_contain_text("5% retained")
    expect(register).to_contain_text("Workshop methods")
    game.load(closed)
    assert game.save() == closed
    game.step(50)
    future = game.save()
    assert 0.05 <= future["research"]["knowledge"] < closed["research"]["knowledge"]
    game.load(closed)
    game.step(50)
    assert game.save() == future
    assert not game.errors, game.errors
    print("PUBLIC_PATENTS_PASS", before["clock"]["tick"], posting["amount"],
          future["research"]["knowledge"], "journal and closure/reload")


if __name__ == "__main__":
    for width, height in ((1600, 1000), (1024, 650)):
        with open_game(width, height, start="play-living") as game:
            run(game)
        print(f"VIEWPORT {width}x{height}")
