"""A real domestic price-locked input truck contributes to the read-only arrival forecast."""
import re

from playwright.sync_api import expect
from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-economy").click()
        policy = page.get_by_test_id("domestic-price-lock")
        policy.select_option("dispatch")
        selected = None
        for _ in range(160):
            game.call("step", 5)
            city = game.save()
            economy = city["economyDomain"]
            firms = {f["id"]: f for f in economy["firms"]["firms"]
                     if f["status"] in ("operating", "distressed")}
            orders = {o["id"]: o for o in economy["orders"]["orders"]}
            for vehicle in economy["freightVehicles"]["vehicles"]:
                cargo = vehicle["shipment"]
                if cargo.get("lockedIndex") is None or cargo["originKind"] != "firm" or cargo["destinationKind"] != "firm":
                    continue
                firm = firms.get(cargo["destinationId"])
                order = orders.get(cargo["orderId"])
                if not firm or not order or order["status"] != "dispatched" or order.get("assignedShipmentId") != cargo["id"]:
                    continue
                stock = next((s["record"] for s in economy["inventories"]["records"]
                              if s["firmId"] == firm["id"] and s["commodity"] == cargo["commodity"] and s["record"]["targetStock"] > 0), None)
                if stock:
                    selected = firm, cargo, order
                    break
            if selected:
                break
        assert selected is not None, "No genuine domestic price-locked dispatched input freight"
        firm, cargo, order = selected
        assert order["quantity"] == cargo["quantity"] > 0
        assert 0.7 <= cargo["lockedIndex"] <= 1.4
        address = next(b for b in city["buildings"]["items"] if b["id"] == firm["buildingId"])
        dispatched = sum(o["quantity"] for o in orders.values() if o["destinationKind"] == "firm" and o["destinationId"] == firm["id"] and o["commodity"] == cargo["commodity"] and o["status"] == "dispatched")
        assert dispatched >= cargo["quantity"]
        game.load(city)
        before = game.call("save")
        game.call("inspect", address["x"], address["y"])
        forecast = page.get_by_test_id("input-arrival-forecast")
        expect(forecast).not_to_have_attribute("open", "")
        forecast.locator("summary").press("Enter")
        expect(forecast).to_contain_text("not a delivery promise")
        expect(forecast).to_contain_text(f"Snapshot at tick {city['clock']['tick']}")
        text = forecast.inner_text()
        known = re.search(r"([\d.]+) units have an optimistic road bound of (\d+)–(\d+) ticks", text)
        unknown = re.search(r"([\d.]+) units: arrival unknown", text)
        assert unknown, text
        if known:
            assert 0 < int(known[2]) <= int(known[3]), text
        else:
            assert "No dispatched units have a usable road bound" in text
        assert abs((float(known[1]) if known else 0.0) + float(unknown[1]) - dispatched) <= 0.11
        assert game.call("save") == before
        game.load(city)
        game.call("inspect", address["x"], address["y"])
        forecast.locator("summary").press("Enter")
        expect(forecast).to_have_text(text, use_inner_text=True)
        assert game.call("save") == before
        print(f"LOCKED_INPUT_FORECAST_PASS {width}x{height}: {cargo['quantity']} locked units, {dispatched} forecast units, index {cargo['lockedIndex']}")


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
