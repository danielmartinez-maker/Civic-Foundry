"""Atomic legal relocation of one municipal utility reserve through the actual Inspector."""
from playwright.sync_api import Error, expect
from rust_game import open_game
from rust_utility_corridor_smoke import check_corridor_contrast


def check(width: int, height: int) -> None:
    with open_game(width, height) as game:
        page = game.page
        page.emulate_media(reduced_motion="reduce")
        game.open_plain(24, 16, seed=42, funds=250_000)
        game.use("road-local", (2, 8), (12, 8))
        game.use("zone-residential", (4, 7), (5, 7))
        game.use("zone-residential", (8, 7), (9, 7))
        game.call("inspect", 4, 7)
        panel = page.get_by_test_id("utility-corridor")
        page.get_by_test_id("reserve-utility-corridor").press("Enter")
        expect(panel).to_contain_text("Reserved for utilities")
        before = game.save()
        rights = before["urbanFabric"]["easements"]
        assert len(rights) == 1
        source = rights[0]["parcelIds"][0]
        target = page.get_by_test_id("utility-corridor-relocation-target")
        relocate = page.get_by_test_id("relocate-utility-corridor")
        expect(target).to_have_value("")
        check_corridor_contrast(page)
        relocate.press("Enter")
        expect(page.locator("#notification")).to_contain_text("Choose a replacement municipal parcel")
        expect(target).to_be_focused()
        assert game.save() == before
        target.select_option(label="Tile (8, 7)")
        relocate.press("Enter")
        expect(page.locator("#notification")).to_contain_text("Municipal utility corridor relocated")
        expect(panel).to_contain_text("No municipal corridor")
        expect(page.locator("#utility-corridor-heading")).to_be_focused()
        moved = game.save()
        rights = moved["urbanFabric"]["easements"]
        assert len(rights) == 1 and rights[0]["parcelIds"][0] != source
        assert moved["treasury"] == before["treasury"]
        game.call("inspect", 8, 7)
        expect(panel).to_contain_text("Reserved for utilities")
        try:
            game.use("road-local", (8, 7))
        except Error as error:
            assert "protected canonical parcel topology" in str(error), error
        else:
            raise AssertionError("Replacement parcel lost protection")
        assert game.save() == moved
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == before
        game.call("inspect", 4, 7)
        expect(panel).to_contain_text("Reserved for utilities")
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == moved
        game.load(moved)
        game.call("inspect", 8, 7)
        expect(panel).to_contain_text("Reserved for utilities")
        assert game.save() == moved
        game.use("road-local", (4, 7))
        assert game.save()["urbanFabric"]["easements"] == rights
    print(f"BLD03_CORRIDOR_RELOCATION_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
