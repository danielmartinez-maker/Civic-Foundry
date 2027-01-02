"""The map: sheets, drawing only what changed, tools, turning, moving and saves."""

from __future__ import annotations

from playwright.sync_api import expect

from rust_game import open_game
from rust_site_rated_wells_smoke import check as check_site_rated_wells
from rust_primary_feeder_smoke import check as check_primary_feeder
from rust_bridge_feeder_cross_smoke import check as check_bridge_feeder_cross


def zones(game) -> dict[tuple[int, int], str]:
    return {(it["x"], it["y"]): it["zone"] for it in game.save()["zoning"]["cells"]}


def roads(game) -> set[tuple[int, int]]:
    return {(it["x"], it["y"]) for it in game.save()["roads"]["cells"]}


def drag(game, start: tuple[int, int], end: tuple[int, int]) -> None:
    """Presses on a cell and moves to another one, without letting go."""
    mouse = game.page.mouse
    mouse.move(*game.on_page(*start))
    mouse.down()
    mouse.move(*game.on_page(*end), steps=8)
    game.settle()


def check_sheets(game) -> None:
    """Pictures load once, when something on the map needs them."""
    loaded: list[str] = []
    game.page.on("request", lambda it: loaded.append(it.url.rsplit("/", 1)[-1]))
    before = game.state()["sheets"]
    game.open_plain(24, 24, seed=1, funds=5_000_000)
    assert not {"sites.png", "public.png"} & set(loaded), loaded
    game.use("road-local", (4, 10), (14, 10))
    game.use("service-fire", (6, 11))
    game.use("service-fire", (8, 11))
    game.settle()
    assert loaded.count("public.png") == 1, loaded
    assert len(loaded) == len(set(loaded)), loaded
    # Marks say which parts of a sheet can have other colors. They come with their sheet.
    sheets = [it for it in loaded if not it.endswith("dyes.png")]
    assert {"public.png", "publicdyes.png"} <= set(loaded), loaded
    assert game.state()["sheets"] == before + len(sheets), (before, loaded)


def check_drawing(game) -> None:
    """A map that stands still costs nothing, and a change shows up at once."""
    before = game.state()["frames"]
    game.settle()
    game.settle()
    assert game.state()["frames"] == before, "nothing changed, but the map was drawn again"
    game.use("zone-industrial", (2, 2))
    game.settle()
    after = game.state()["frames"]
    assert after > before, "a change was not drawn"
    game.settle()
    assert game.state()["frames"] == after


def check_tools(game) -> None:
    page = game.page
    page.get_by_test_id("tool-zone-residential").click()
    game.click_cell(6, 6)
    assert zones(game)[6, 6] == "residential"

    page.keyboard.press("e")
    assert game.state()["turn"] == 1
    page.get_by_test_id("tool-zone-commercial").click()
    game.click_cell(7, 6)
    assert zones(game)[7, 6] == "commercial"

    page.get_by_test_id("tool-road-local").click()
    game.call("lookAt", 5, 4)
    game.settle()
    drag(game, (3, 3), (8, 6))
    page.mouse.up()
    expected = {(x, 3) for x in range(3, 9)} | {(8, y) for y in range(4, 7)}
    assert expected <= roads(game), roads(game)

    # Backwards, across a street, on a turned map.
    page.get_by_test_id("tool-zone-industrial").click()
    before = zones(game)
    for is_cancelled in (True, False):
        drag(game, (6, 4), (4, 2))
        expect(page.locator("[data-tool-hint]")).to_contain_text("6 to zone, 3 skipped")
        assert zones(game) == before, "a preview must not change the city"
        if is_cancelled:
            page.keyboard.press("Escape")
        page.mouse.up()
        if is_cancelled:
            assert zones(game) == before, "Escape must cancel"
    after = zones(game)
    for x in (4, 5, 6):
        assert (after.get((x, 2)), after.get((x, 3)), after.get((x, 4))) == ("industrial", None, "industrial")
    page.keyboard.press("2")
    page.keyboard.press("Shift+ArrowDown")
    page.keyboard.press("Enter")
    after = zones(game)
    assert after[4, 2] == after[5, 2] == "commercial", after


def check_camera(game) -> None:
    page = game.page
    city = game.call("save")
    before = game.on_page(6, 6)
    box = page.get_by_test_id("world-canvas").bounding_box()
    middle = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
    page.mouse.move(*middle)
    page.mouse.down(button="middle")
    page.mouse.move(middle[0] + 45, middle[1] - 25, steps=4)
    page.mouse.up(button="middle")
    after = game.on_page(6, 6)
    moved = after[0] - before[0], after[1] - before[1]
    assert max(abs(moved[0] - 45), abs(moved[1] + 25)) < 0.01, moved
    page.mouse.wheel(0, -120)
    game.settle()
    assert 1 < game.state()["zoom"] <= 2.5
    for _ in range(40):
        page.mouse.wheel(0, 120)
    game.settle()
    assert game.state()["zoom"] >= 0.45
    assert game.call("save") == city, "looking around must not change the city"


def check_saves(game) -> None:
    page = game.page
    page.get_by_test_id("save").click()
    expect(page.locator("#notification")).to_contain_text("City saved")
    game.use("zone-industrial", (10, 10))
    assert zones(game)[10, 10] == "industrial"
    page.get_by_test_id("load").click()
    expect(page.locator("#notification")).to_contain_text("City loaded")
    after = zones(game)
    assert (10, 10) not in after
    assert after[6, 6] == "residential"


def main() -> None:
    with open_game(1720, 1080) as game:
        check_sheets(game)
        game.open_plain(40, 24, seed=4242, funds=1_000_000)
        state = game.state()
        assert (state["zoom"], state["turn"]) == (1, 0), state
        # A cell is a diamond of 64 by 32.
        corner, right, below = (game.on_page(*it) for it in ((5, 5), (6, 5), (5, 6)))
        assert (right[0] - corner[0], right[1] - corner[1]) == (32, 16)
        assert (below[0] - corner[0], below[1] - corner[1]) == (-32, 16)
        # What the first click on a tool brings up is over by now.
        game.page.wait_for_timeout(600)
        check_drawing(game)
        check_tools(game)
        check_camera(game)
        check_saves(game)
    for viewport in ((1600, 1000), (1024, 650)):
        check_primary_feeder(*viewport)
        check_bridge_feeder_cross(*viewport)
    for viewport in ((1600, 1000), (1024, 650)):
        check_site_rated_wells(*viewport)
    print("RUST_MAP_SMOKE_PASS")


if __name__ == "__main__":
    main()
