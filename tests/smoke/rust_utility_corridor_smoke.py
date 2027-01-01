"""Protect and release a surveyed utility corridor through the actual Inspector."""

from playwright.sync_api import Error, expect
from readable import low_contrast
from rust_game import open_game


def check_corridor_contrast(page):
    """Every corridor label and instruction is readable in either contrast mode."""
    for strength, limits in (("standard", (4.5, 3)), ("strong", (7, 4.5))):
        page.get_by_test_id("contrast").select_option(strength)
        faint = [line for line in low_contrast(page, *limits) if "utility-corridor" in line]
        assert not faint, f"{strength} corridor contrast: {faint}"
    page.get_by_test_id("contrast").select_option("standard")


def check(width: int, height: int) -> None:
    with open_game(width, height) as game:
        page = game.page
        page.emulate_media(reduced_motion="reduce")
        game.open_plain(24, 16, seed=42, funds=250_000)
        game.use("road-local", (2, 8), (12, 8))
        game.use("zone-residential", (4, 7), (5, 7))
        game.call("inspect", 4, 7)
        panel = page.get_by_test_id("utility-corridor")
        reserve = page.get_by_test_id("reserve-utility-corridor")
        release = page.get_by_test_id("release-utility-corridor")
        expect(panel).to_contain_text("No municipal corridor")
        check_corridor_contrast(page)
        before = game.save()
        reserve.press("Enter")
        expect(panel).to_contain_text("Reserved for utilities")
        expect(release).to_be_visible()
        check_corridor_contrast(page)
        reserved = game.save()
        assert reserved["treasury"] == before["treasury"]
        assert len(reserved["urbanFabric"]["easements"]) == 1
        try:
            game.use("bulldoze", (4, 7))
        except Error as error:
            assert "protected canonical parcel topology" in str(error), error
        else:
            raise AssertionError("A protected municipal parcel was cleared")
        assert game.save() == reserved
        page.get_by_test_id("undo").press("Enter")
        expect(panel).to_contain_text("No municipal corridor")
        assert game.save()["urbanFabric"] == before["urbanFabric"]
        page.get_by_test_id("redo").press("Enter")
        expect(panel).to_contain_text("Reserved for utilities")
        game.load(reserved)
        game.call("inspect", 4, 7)
        expect(panel).to_contain_text("Reserved for utilities")
        release.press("Enter")
        expect(panel).to_contain_text("No municipal corridor")
        assert game.save()["urbanFabric"]["easements"] == []
        game.use("bulldoze", (4, 7))
        assert game.save()["urbanFabric"] != reserved["urbanFabric"]
    print(f"UTL07_CORRIDOR_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
