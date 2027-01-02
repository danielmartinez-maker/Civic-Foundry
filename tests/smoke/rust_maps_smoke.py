"""Maps that ship with the game: starting one from the menu, building there, and its save."""

from __future__ import annotations

from playwright.sync_api import expect

from rust_game import open_game
from rust_drought_reserve_smoke import check as check_drought_reserve
from rust_market_charter_smoke import main as check_market_charter

ROAD = 45
ROAD_END = 34
FUNDS = 250_000


def main() -> None:
    with open_game(1720, 1080, start="play-valley") as game:
        page = game.page
        game.settle()
        expect(page.locator("#city-menu")).not_to_be_visible()
        assert "Mountain Valley" in game.notice(), game.notice()
        city = game.save()
        assert city["world"]["scenarioId"] == "mountain-valley", city["world"]["scenarioId"]
        assert city["treasury"]["balance"] == FUNDS, city["treasury"]["balance"]
        roads = {(it["x"], it["y"]) for it in city["roads"]["cells"]}
        assert roads == {(ROAD, y) for y in range(ROAD_END, 72)}, roads

        # The end of the road is in view and free to build at.
        page.get_by_test_id("tool-zone-residential").click()
        game.click_cell(ROAD - 1, ROAD_END + 1)
        zones = {(it["x"], it["y"]) for it in game.save()["zoning"]["cells"]}
        assert (ROAD - 1, ROAD_END + 1) in zones, zones

        page.get_by_test_id("save").click()
        expect(page.locator("#notification")).to_contain_text("City saved")
        saved = game.save()
        page.get_by_test_id("load").click()
        expect(page.locator("#notification")).to_contain_text("City loaded")
        loaded = game.save()
        assert loaded["world"] == saved["world"] and loaded["zoning"] == saved["zoning"]

        # Another city would replace the one that is open.
        page.locator('[data-do="menu"]').first.click()
        expect(page.locator('#city-menu [data-do="play-valley"]')).not_to_be_visible()
    check_market_charter()
    for viewport in ((1600, 1000), (1024, 650)):
        check_drought_reserve(*viewport)
    print("RUST_MAPS_SMOKE_PASS")


if __name__ == "__main__":
    main()
