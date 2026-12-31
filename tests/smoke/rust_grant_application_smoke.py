"""Apply for a named project in a real city, take its advance, then reload."""

from playwright.sync_api import expect

from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        page = game.page
        page.get_by_test_id("tab-city").click()
        form = page.locator("[data-grant-application]")
        expect(form).to_be_visible()
        before = game.save()
        for project in ("health", "parks", "services", "work"):
            form.get_by_role("combobox").select_option(project)
            form.get_by_role("button", name="Apply for a grant").click()
            now = game.save()
            offer = now.get("grants", {}).get("offer")
            if offer:
                break
            assert now == before, "a rejected application changed the city"
        else:
            raise AssertionError("Expected the starting city to have an eligible project")
        assert offer["project"] == project
        assert now["treasury"] == before["treasury"], "application credited cash"
        expect(form).to_be_hidden()
        game.load(now)
        accept = page.get_by_role("button", name="Accept the grant")
        if not accept.is_visible():
            page.get_by_test_id("tab-city").click()
        accept.click()
        accepted = game.save()
        assert accepted["grants"]["accepted"]["project"] == project
        assert "offer" not in accepted["grants"]
        assert accepted["treasury"]["balance"] == before["treasury"]["balance"] + offer["amount"] / 2
        expect(page.get_by_role("button", name="Accept the grant")).to_be_hidden()
        game.load(accepted)
        assert game.save()["grants"] == accepted["grants"]
        print(f"GOV03_APPLICATION_PASS {width}x{height}: {project}, advance {offer['amount'] / 2:g}")


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
