"""Verify a temporary complete road closure does not change a municipal utility right."""
from playwright.sync_api import Error, expect
from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height) as game:
        page = game.page
        page.emulate_media(reduced_motion="reduce")
        game.open_plain(24, 16, seed=42, funds=250_000)
        for start, end in (
            ((2, 8), (12, 8)), ((4, 8), (4, 11)),
            ((4, 11), (7, 11)), ((7, 11), (7, 8)),
        ):
            game.use("road-local", start, end)
        game.use("zone-residential", (4, 7), (5, 7))
        game.call("inspect", 4, 7)
        page.get_by_test_id("reserve-utility-corridor").press("Enter")
        expect(page.get_by_test_id("utility-corridor")).to_contain_text("Reserved for utilities")
        reserved = game.save()["urbanFabric"]
        game.call("inspect", 4, 8)
        works = page.get_by_test_id("road-work-zones")
        works.get_by_label("Work zone duration").select_option("10")
        works.get_by_role("button", name="Start complete closure toward (5, 8)").press("Enter")
        expect(works).to_contain_text("completely closed until tick")
        both = game.save()
        assert both["urbanFabric"] == reserved
        incident = both["transportation3R"]["incidents"]
        assert len(incident["incidents"]) == 1
        assert incident["incidents"][0]["capacityMultiplier"] == 0
        try:
            game.use("road-local", (4, 7))
        except Error as error:
            assert "protected canonical parcel topology" in str(error), error
        else:
            raise AssertionError("A protected parcel was built through during a closure")
        assert game.save() == both
        game.load(both)
        game.call("inspect", 4, 7)
        page.get_by_test_id("release-utility-corridor").press("Enter")
        assert game.save()["urbanFabric"]["easements"] == []
        assert game.save()["transportation3R"]["incidents"] == incident
        game.call("inspect", 4, 8)
        works.get_by_role("button", name="Clear work toward (5, 8)").press("Enter")
        assert not game.save()["transportation3R"]["incidents"]["incidents"]
        assert game.save()["urbanFabric"]["easements"] == []
    print(f"BLD02_UTL07_CROSS_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
