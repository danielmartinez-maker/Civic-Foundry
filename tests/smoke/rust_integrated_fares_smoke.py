"""Play the optional connecting-fare policy in actual game package contents."""

from playwright.sync_api import expect
from rust_game import open_game


def main() -> None:
    for width, height in [(1600, 1000), (1024, 650)]:
        with open_game(width, height) as game:
            page = game.page
            game.open_plain(40, 24, seed=86389, funds=200_000)
            page.get_by_test_id("tab-transit").click()
            policy = page.get_by_test_id("integrated-fares-toggle")
            expect(policy).to_have_attribute("aria-pressed", "false")
            assert "integratedFares" not in game.save()["transit"]["network"]
            game.use("road-local", (3, 9), (30, 9))
            places = [(5, 8), (15, 8), (28, 8)]
            for place in places:
                game.use("transit-metro-station", place)
            stops = game.save()["transit"]["network"]["stops"]
            a, b, c = [
                next(stop["id"] for stop in stops if (stop["x"], stop["y"]) == place)
                for place in places
            ]
            if not policy.is_visible():
                page.get_by_test_id("tab-transit").click()
            for name, origin, destination, fare in [("Metro A", a, b, "4"), ("Metro B", b, c, "6")]:
                page.get_by_test_id("transit-mode").select_option("metro")
                page.get_by_test_id("transit-name").fill(name)
                page.get_by_test_id("create-transit-line").click()
                page.get_by_test_id("transit-origin").select_option(origin)
                page.get_by_test_id("transit-destination").select_option(destination)
                page.get_by_test_id("set-transit-route").click()
                page.get_by_test_id("dig-metro-tunnels").click()
                page.get_by_test_id("transit-headway").fill("20")
                page.get_by_test_id("transit-fare").fill(fare)
                page.get_by_test_id("transit-enabled").check()
                page.get_by_test_id("apply-transit-config").click()

            def plan(expected):
                game.call("inspect", *places[0])
                page.get_by_test_id("stop-journey-destination").select_option(c)
                page.get_by_role("button", name="Estimate journey").click()
                result = page.get_by_test_id("stop-journey-result")
                expect(result).to_contain_text(expected)
                expect(result).to_contain_text("Board Metro A")
                expect(result).to_contain_text("Board Metro B")

            plan("Fare: $10.00")
            funds = game.state()["funds"]
            policy.focus()
            page.keyboard.press("Space")
            expect(policy).to_have_attribute("aria-pressed", "true")
            assert game.save()["transit"]["network"]["integratedFares"] is True
            assert game.state()["funds"] == funds
            plan("Fare: $7.00")
            expect(page.get_by_test_id("stop-journey-result")).to_contain_text("actual boarding")

            save = game.save()
            game.load(save)
            if not policy.is_visible():
                page.get_by_test_id("tab-transit").click()
            expect(policy).to_have_attribute("aria-pressed", "true")
            plan("Fare: $7.00")
            policy.click()
            assert "integratedFares" not in game.save()["transit"]["network"]
            plan("Fare: $10.00")
            assert game.state()["funds"] == funds and game.state()["speed"] == 0
        print(f"INTEGRATED_FARES_PASS {width}x{height}: actual policy, fare estimates, keyboard, persistence")


if __name__ == "__main__":
    main()
