"""Restore Market Street through the live Transit panel and reload its council verdict."""

from playwright.sync_api import expect

from rust_game import open_game


def main() -> None:
    for width, height in [(1600, 1000), (1024, 650)]:
        with open_game(width, height, start="play-market-charter") as game:
            page = game.page
            charter = page.get_by_test_id("market-street-charter")
            assert game.state()["speed"] == 0
            assert game.save()["world"]["scenarioId"] == "market-street-1954"
            page.get_by_test_id("tab-city").click()
            expect(charter).to_contain_text("No qualifying bus line")
            page.get_by_test_id("tab-transit").click()
            selector = page.get_by_test_id("transit-line")
            option = selector.locator("option").filter(has_text="Market Street")
            selector.select_option(value=option.get_attribute("value"))
            enabled = page.get_by_test_id("transit-enabled")
            expect(enabled).not_to_be_checked()
            enabled.check()
            page.get_by_test_id("apply-transit-config").click()
            game.step(100)
            page.get_by_test_id("tab-city").click()
            expect(charter).to_contain_text("Charter renewed at tick")
            won = game.save()["goals"]["marketStreetWonAt"]
            assert won in (50, 100), won
            page.get_by_test_id("save").click()
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            assert game.save()["goals"]["marketStreetWonAt"] == won
            page.locator('[data-do="menu"]').first.click()
            expect(page.locator('[data-do="play-market-charter"]')).to_be_hidden()
    print("RUST_MARKET_CHARTER_SMOKE_PASS (2 viewports)")


if __name__ == "__main__":
    main()
