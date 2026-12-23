from __future__ import annotations

from playwright.sync_api import expect

from rust_game import open_game


def main() -> None:
    for width, height in [(1600, 1000), (1024, 650)]:
        with open_game(width, height) as game:
            page = game.page
            game.open_plain(28, 16, seed=108, funds=500_000)
            game.use("road-local", (11, 7), (13, 7))
            segments = ["s:legacy:11,7>12,7", "s:legacy:12,7>13,7"]
            save = game.save()
            save["pavementWear"] = [
                {"segmentId": segments[0], "wearBasisPoints": 450},
                {"segmentId": segments[1], "wearBasisPoints": 120},
            ]
            game.load(save)
            funds = game.state()["funds"]

            game.click_cell(11, 7)
            inspector = page.locator("#inspector-content")
            quote = page.get_by_test_id("resurface-road")
            expect(inspector).to_contain_text("Pavement condition: 95.5%")
            expect(quote).to_have_text("Resurface for $45")
            quote.press("Enter")
            expect(inspector).to_contain_text("Pavement condition: 100.0%")
            expect(quote).to_have_count(0)
            worn = [{"segmentId": segments[1], "wearBasisPoints": 120}]
            assert game.state()["funds"] == funds - 45
            assert game.save()["pavementWear"] == worn

            page.get_by_test_id("save").click()
            expect(page.locator("#notification")).to_contain_text("City saved")
            page.get_by_test_id("load").click()
            expect(page.locator("#notification")).to_contain_text("City loaded")
            assert game.state()["funds"] == funds - 45
            assert game.save()["pavementWear"] == worn
        print("RUST_PAVEMENT_SMOKE_PASS", width, height)


if __name__ == "__main__":
    main()
