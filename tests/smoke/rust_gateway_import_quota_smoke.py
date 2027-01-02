"""Actual regional gateway quota routing, grandfathered arrivals and saves."""

from playwright.sync_api import expect
from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        page = game.page
        before = game.save()
        gates = before["economyDomain"]["trade"]["gateways"]
        assert len(gates) >= 2
        initial_trucks = before["economyDomain"]["freightVehicles"]
        selected = gates[0]

        def quota(gate, value):
            game.call("inspect", int(gate["x"]), int(gate["y"]))
            picker = page.get_by_test_id("gateway-quota-choice")
            picker.select_option(value)
            page.get_by_test_id("apply-gateway-import-quota").press("Enter")
            expect(picker).to_be_focused()

        for gate in gates[1:]:
            quota(gate, "0")
        quota(selected, "60")
        active = game.save()
        rules = active["economyDomain"]["gatewayImportQuotas"]
        assert {r["gatewayId"]: r["units"] for r in rules} == {
            gate["id"]: (60 if gate == selected else 0) for gate in gates
        }
        assert active["economyDomain"]["freightVehicles"] == initial_trucks
        page.get_by_test_id("undo").click()
        assert all(r["gatewayId"] != selected["id"]
                   for r in game.save()["economyDomain"]["gatewayImportQuotas"])
        page.get_by_test_id("redo").click()
        assert game.save() == active
        existing = {v["id"] for v in initial_trucks["vehicles"]}
        observed = False
        for _ in range(160):
            game.step(5)
            current = game.save()
            for vehicle in current["economyDomain"]["freightVehicles"]["vehicles"]:
                shipment = vehicle["shipment"]
                if vehicle["id"] not in existing and shipment["originKind"] == "gateway":
                    assert shipment["originId"] == selected["id"]
                    observed = True
            if observed:
                break
        assert observed, "No actual newly booked import"
        game.load(current)
        assert game.save() == current
        for gate in gates:
            quota(gate, "legacy")
        cleared = game.save()
        assert "gatewayImportQuotas" not in cleared["economyDomain"]
        assert cleared["economyDomain"]["freightVehicles"] == current["economyDomain"]["freightVehicles"]
        game.step(100)
        expected = game.save()
        game.load(cleared)
        game.step(100)
        assert game.save() == expected
    print(f"REG02_GATEWAY_IMPORT_QUOTA_PASS {width}x{height}")


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
