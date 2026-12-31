"""Read a subdivision survey on a new city without altering the map or its saved file."""

from playwright.sync_api import expect

from rust_game import open_game


def survey(game):
    section = game.page.get_by_test_id("subdivision-survey")
    section.locator("summary").focus()
    section.locator("summary").press("Enter")
    expect(section.locator("summary")).to_be_focused()
    return section


def check_subdivision(game):
    for width, height in [(1600, 1000), (1024, 650)]:
        game.page.set_viewport_size({"width": width, "height": height})
        game.open_plain(24, 16, seed=42, funds=250_000)
        game.use("road-local", (2, 8), (12, 8))
        game.use("zone-residential", (4, 7), (5, 7))
        before = game.call("save")
        game.call("inspect", 4, 7)
        panel = survey(game)
        expect(panel).to_contain_text("Meets the area and street-frontage minimums")
        expect(panel).to_contain_text("400.0 m²")
        expect(panel).to_contain_text("20.0 m")
        assert panel.evaluate("e => e.scrollWidth <= e.clientWidth + 1")
        assert game.call("save") == before
        game.call("inspect", 4, 8)
        expect(game.page.get_by_test_id("subdivision-survey")).to_have_count(0)
        game.use("zone-residential", (8, 7))
        game.call("inspect", 8, 7)
        expect(survey(game)).to_contain_text("Below the district minimum")


def main():
    with open_game() as game:
        check_subdivision(game)
    print("RUST_SUBDIVISION_SURVEY_PASS")


if __name__ == "__main__":
    main()
