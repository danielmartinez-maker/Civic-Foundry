"""Sample the Market Street bus terminal without consuming seats, time or rider cash."""

from playwright.sync_api import expect

from rust_game import open_game


def main() -> None:
    for width, height in [(1600, 1000), (1024, 650)]:
        with open_game(width, height, start="play-market-charter") as game:
            page = game.page
            assert game.state()["speed"] == 0
            terminal = game.save()["transit"]["network"]["stops"][0]
            game.call("inspect", int(terminal["x"]), int(terminal["y"]))
            before = game.call("save")
            check = page.get_by_role("button", name="Check boarding capacity")
            result = page.get_by_test_id("terminal-capacity-result")
            check.focus()
            page.keyboard.press("Enter")
            expect(result).to_contain_text("Boarding snapshot at tick 0")
            expect(result).to_contain_text("0.0 of 4.0 waiting passengers can board")
            expect(result).to_contain_text("4.0 without a matching open vehicle")
            expect(result).to_contain_text("Market Street · forward")
            page.get_by_role("button", name="Check intermodal transfers").click()
            expect(page.get_by_test_id("intermodal-transfer-result")).not_to_be_empty()
            expect(result).to_contain_text("0.0 of 4.0")
            assert game.call("save") == before
            # Selecting another stop must not show the previous terminal's queue.
            other = game.save()["transit"]["network"]["stops"][1]
            game.call("inspect", int(other["x"]), int(other["y"]))
            before = game.call("save")
            expect(result).to_be_empty()
            check.click()
            expect(result).to_contain_text("0.0 of 0.0 waiting passengers can board")
            assert game.call("save") == before
        print(f"TERMINAL_CAPACITY_PASS {width}x{height}: real waiting cohort, keyboard, stop switch, exact save")


if __name__ == "__main__":
    main()
