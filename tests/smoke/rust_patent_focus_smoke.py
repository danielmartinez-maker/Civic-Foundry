"""A changing patent quote preserves keyboard focus and never rewrites other forms."""
from playwright.sync_api import expect

from rust_game import open_game


def run(game):
    page = game.page
    game.call("setSpeed", 0)
    college = (50, 40)
    game.use("college", college)
    draft = game.save()
    draft["research"] = {"effort": "leading", "knowledge": 0.24}
    game.load(draft)
    game.call("inspect", *college)
    form = page.locator("#inspector-content").get_by_test_id("research-patents")
    button = form.get_by_role("button", name="File research patent")
    effort = page.get_by_test_id("research-effort")
    heading = form.get_by_role("heading", name="Research patents")
    expect(button).to_have_count(0)
    effort.focus()
    game.step(50)
    expect(button).to_be_visible()
    expect(effort).to_be_focused()
    expect(effort).to_have_value("Leading")
    button.focus()
    previous = game.save()["research"]["knowledge"]
    game.step(50)
    assert game.save()["research"]["knowledge"] > previous
    expect(button).to_be_visible()
    expect(button).to_be_focused()

    # Another valid city with enough earned knowledge, but no ongoing effort.
    draft = game.save()
    draft["research"] = {"knowledge": 0.251}
    game.load(draft)
    game.call("inspect", *college)
    expect(button).to_be_visible()
    button.focus()
    game.step(50)
    assert game.save()["research"]["knowledge"] < 0.25
    expect(button).to_have_count(0)
    expect(heading).to_be_focused()
    assert not game.errors, game.errors
    print("PATENT_LIVE_FOCUS_PASS")


if __name__ == "__main__":
    for width, height in ((1600, 1000), (1024, 650)):
        with open_game(width, height, start="play-living") as game:
            run(game)
        print(f"VIEWPORT {width}x{height}")
