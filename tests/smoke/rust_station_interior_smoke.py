"""Play the metro access retrofit on the actual desktop/browser build."""

from playwright.sync_api import expect

from rust_game import open_game


def main() -> None:
    for width, height in [(1600, 1000), (1024, 650)]:
        with open_game(width, height) as game:
            page = game.page
            game.open_plain(40, 24, seed=82913, funds=200_000)
            game.use("road-local", (3, 9), (30, 9))
            places = [(5, 8), (15, 8), (28, 8)]
            for place in places:
                game.use("transit-metro-station", place)
            stops = game.save()["transit"]["network"]["stops"]
            a, b, c = [
                next(stop["id"] for stop in stops if (stop["x"], stop["y"]) == place)
                for place in places
            ]
            page.get_by_test_id("tab-transit").click()
            page.get_by_test_id("transit-mode").select_option("metro")
            page.get_by_test_id("transit-name").fill("Crosstown Metro")
            page.get_by_test_id("create-transit-line").click()
            page.get_by_test_id("transit-origin").select_option(a)
            page.get_by_test_id("transit-destination").select_option(b)
            page.get_by_test_id("set-transit-route").click()
            page.get_by_test_id("transit-append-stop").select_option(c)
            page.get_by_test_id("append-transit-stop").click()
            page.get_by_test_id("dig-metro-tunnels").click()
            page.get_by_test_id("transit-enabled").check()
            page.get_by_test_id("apply-transit-config").click()

            interior = page.get_by_test_id("station-interior")
            control = page.get_by_test_id("station-interior-action")
            result = page.get_by_test_id("stop-journey-result")

            def inspect(at):
                game.call("inspect", *at)

            def plan(to, step_free=True):
                page.get_by_test_id("stop-journey-destination").select_option(to)
                planner = page.get_by_role("form", name="Transit journey estimate")
                planner.get_by_role("checkbox").set_checked(step_free)
                planner.get_by_role("button", name="Estimate journey").click()

            def condition():
                return next(
                    stop.get("interiorAccess")
                    for stop in game.save()["transit"]["network"]["stops"]
                    if stop["id"] == b
                )

            inspect(places[0])
            plan(b)
            expect(result).to_contain_text("Board Crosstown Metro")
            inspect(places[1])
            expect(interior).to_contain_text("Unassessed")
            expect(page.get_by_role("checkbox", name="Low-gradient stop approaches only")).to_be_visible()
            assert condition() is None
            funds = game.state()["funds"]
            control.focus()
            page.keyboard.press("Enter")
            expect(interior).to_contain_text("Stairs only")
            expect(page.get_by_role("checkbox", name="Avoid known step-free barriers")).to_be_visible()
            expect(control).to_be_focused()
            assert condition() == "stairsOnly" and game.state()["funds"] == funds

            plan(c)
            expect(result).to_contain_text("No route")
            plan(c, step_free=False)
            expect(result).to_contain_text("Board Crosstown Metro")
            inspect(places[0])
            plan(b)
            expect(result).to_contain_text("No route")
            plan(c)
            expect(result).to_contain_text("Board Crosstown Metro")

            inspect(places[1])
            expect(control).to_contain_text("Install lift")
            control.click()
            assert condition() == "liftOperating" and game.state()["funds"] == funds - 1_500
            paid = game.state()["funds"]
            page.get_by_role("button", name="Undo Station interior access (Ctrl+Z)").click()
            inspect(places[1])
            assert condition() == "stairsOnly" and game.state()["funds"] == funds
            page.get_by_role("button", name="Redo Station interior access (Ctrl+Y)").click()
            inspect(places[1])
            assert condition() == "liftOperating" and game.state()["funds"] == paid
            plan(c)
            expect(result).to_contain_text("Board Crosstown Metro")
            control.click()
            expect(interior).to_contain_text("Lift out of service")
            assert condition() == "liftOffline" and game.state()["funds"] == paid
            outage_save = game.save()
            game.load(outage_save)
            inspect(places[1])
            expect(interior).to_contain_text("Lift out of service")
            plan(c)
            expect(result).to_contain_text("No route")
            control.click()
            assert condition() == "liftOperating" and game.state()["funds"] == paid
            plan(c)
            expect(result).to_contain_text("Board Crosstown Metro")
            assert game.state()["speed"] == 0
        print(f"STATION_INTERIOR_PASS {width}x{height}: retrofit, route, outage, reload, recovery")


if __name__ == "__main__":
    main()
