"""LOG-03: select a real receiving window, cross the boundary and reopen its save."""

from playwright.sync_api import expect

from rust_game import open_game


def run(width: int, height: int) -> None:
    with open_game(width, height) as game:
        game.open_plain(40, 24, seed=80210, funds=100_000)
        page = game.page
        tab = page.get_by_test_id("tab-economy")
        tab.click()
        field = page.get_by_label("When firms accept deliveries")
        status = page.get_by_test_id("receiving-status")
        expect(field).to_have_value("anytime")
        before = game.save()
        assert "receivingWindow" not in before["economyDomain"]["freightVehicles"]
        field.select_option("late")
        expect(status).to_contain_text("receiving is closed")
        game.step(24)
        expect(status).to_contain_text("tick 25")
        saved = game.save()
        assert saved["saveFormat"] == 2
        assert saved["economyDomain"]["freightVehicles"]["receivingWindow"] == "late"
        game.load(saved)
        if not field.is_visible():
            tab.click()
        expect(field).to_have_value("late")
        game.step(1)
        expect(status).to_contain_text("receiving is open")
        field.select_option("anytime")
        assert "receivingWindow" not in game.save()["economyDomain"]["freightVehicles"]


if __name__ == "__main__":
    run(1600, 1000)
    run(1024, 650)
    print("RUST_RECEIVING_WINDOWS_PASS")
