"""Cross-check three independently integrated controls against one actual city."""

from playwright.sync_api import expect
from rust_game import open_game
from rust_gamepad_inspection_smoke import device


def check(width, height):
    with open_game(width, height, start="play-living", prepare=device) as game:
        page = game.page
        game.call("setSpeed", 0)
        game.step(50)
        page.get_by_test_id("tab-housing").click()
        page.get_by_test_id("household-kind-history").select_option("on")
        recorded_on = game.save()
        assert recorded_on["residents"]["recordHouseholdKindHistory"] is True
        page.get_by_test_id("tab-economy").click()
        old = recorded_on["economyDomain"]["freightVehicles"]["dispatchCapacity"]
        page.get_by_test_id("expand-freight-slots").press("Enter")
        purchased = game.save()
        assert purchased["economyDomain"]["freightVehicles"]["dispatchCapacity"] == old + 5
        assert purchased["treasury"]["balance"] == recorded_on["treasury"]["balance"] - 2500
        assert purchased["residents"] == recorded_on["residents"]

        # Browser-only controller navigation must not buy a second contract,
        # change the recorder, or alter any other authoritative city state.
        page.locator('[data-do="menu"]').click()
        page.locator("#gamepad-navigation").select_option("on")
        page.locator('[data-do="play"]').click()
        game.call("inspect", 5, 5)
        game.call("lookAt", 5, 5)
        game.settle()
        page.get_by_test_id("tool-road-local").click()
        page.locator("#world").focus()
        polls = page.evaluate("pad.held = []; pad.polls")
        page.wait_for_function("(p) => pad.polls > p", arg=polls)
        page.evaluate("pad.held = [15]")
        page.wait_for_function("() => JSON.stringify(JSON.parse(__civicApp.state()).marked) === '[6,5]'")
        polls = page.evaluate("pad.held = []; pad.polls")
        page.wait_for_function("(p) => pad.polls > p", arg=polls)
        page.evaluate("pad.held = [0]")
        page.wait_for_function("() => JSON.parse(__civicApp.state()).selected?.x === 6")
        assert game.save() == purchased
        polls = page.evaluate("pad.held = []; pad.polls")
        page.wait_for_function("(p) => pad.polls > p", arg=polls)
        page.get_by_test_id("tab-economy").click()
        expect(page.get_by_test_id("freight-expansion-status")).to_contain_text(f"{old + 5} to {old + 10}")

        # Both persistent choices must survive actual simulation and reload.
        game.step(50)
        after = game.save()
        last = after["residents"]["months"][-1]
        assert len(last["byKind"]) == 7 and last["people"] > 0
        assert sum(row["people"] for row in last["byKind"]) == last["people"]
        assert after["economyDomain"]["freightVehicles"]["dispatchCapacity"] == old + 5
        game.load(purchased)
        game.step(50)
        assert game.save() == after
        print(f"LOG02_HOU03_UX03_CROSS_PASS {width}x{height}: {old + 5} slots, {last['people']} residents")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
