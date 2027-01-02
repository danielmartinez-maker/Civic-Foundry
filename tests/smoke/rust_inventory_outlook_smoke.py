"""Check a real delivery in the packaged game's firm inspector at two window sizes."""

import re

from playwright.sync_api import expect

from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        # The seeded Living City first fills its input targets, then naturally
        # uses stock while a subsequent dispatched order is still on the road.
        # Do not edit on-hand quantities: doing so would break the books.
        selected = None
        for _ in range(160):
            tick = game.state()["tick"]
            game.call("step", min(50, max(5, 500 - tick)))
            save = game.save()
            economy = save["economyDomain"]
            firms = {f["id"]: f for f in economy["firms"]["firms"] if f["status"] in ("operating", "distressed")}
            cargo = [v["shipment"] for v in economy["freightVehicles"]["vehicles"] if
                     v["shipment"]["destinationKind"] == "firm" and v["shipment"]["destinationId"] in firms]
            for incoming in cargo:
                firm = firms[incoming["destinationId"]]
                commodity = incoming["commodity"]
                stock = next((s["record"] for s in economy["inventories"]["records"]
                              if s["firmId"] == firm["id"] and s["commodity"] == commodity), None)
                if not stock or stock["targetStock"] <= 0:
                    continue
                units = sum(s["quantity"] for s in cargo
                            if s["destinationId"] == firm["id"] and s["commodity"] == commodity)
                gap = max(0.0, stock["targetStock"] - (stock["onHand"] + units))
                if gap > 0.05 and stock["onHand"] > 0 and units > 0:
                    selected = (firm, commodity, stock, units, gap)
                    break
            if selected:
                break
        assert selected is not None, "No actual positive input stock gap on dispatched freight"
        firm, commodity, stock, units, gap = selected
        building = next(b for b in save["buildings"]["items"] if b["id"] == firm["buildingId"])
        orders = [o for o in economy["orders"]["orders"] if
                  o["destinationKind"] == "firm" and o["destinationId"] == firm["id"] and o["commodity"] == commodity]
        dispatched = sum(o["quantity"] for o in orders if o["status"] == "dispatched")
        waiting = sum(o["quantity"] for o in orders if o["status"] == "waiting")
        assert abs(dispatched - units) <= 1e-9
        print(f"Natural ledger at tick {save['clock']['tick']}: firm {firm['id']}, on hand {stock['onHand']}, target {stock['targetStock']}, dispatched {dispatched}, waiting {waiting}, gap {gap}")
        def units_text(value):
            return "less than 0.1" if 0.0 < value < 0.05 else game.page.evaluate("(v) => v.toFixed(1)", value)
        # This is the unmodified genuine save, verified by the game's own loader.
        game.load(save)
        before = game.call("save")
        game.call("inspect", building["x"], building["y"])
        inspector = game.page.locator("#inspector-content")
        for text in ("Stock outlook", f"{units_text(stock['onHand'])} on hand / {units_text(stock['targetStock'])} target",
                     f"{units_text(dispatched)} in transit / {units_text(waiting)} awaiting dispatch",
                     f"{units_text(gap)} units short of target"):
            expect(inspector).to_contain_text(text)
        forecast = game.page.get_by_test_id("input-arrival-forecast")
        expect(forecast).not_to_have_attribute("open", "")
        forecast.locator("summary").press("Enter")
        expect(forecast).to_contain_text("arrival unknown")
        expect(forecast).to_contain_text("Dispatched inputs only")
        expect(forecast).to_contain_text("not a delivery promise")
        expect(forecast).to_contain_text("Snapshot at tick")
        first = forecast.inner_text()
        assert "optimistic road bound" in first or "No dispatched units have a usable road bound" in first
        unknown = re.search(r"([\d.]+) units: arrival unknown", first)
        assert unknown, first
        bounded = re.search(r"([\d.]+) units have an optimistic road bound of (\d+)–(\d+) ticks", first)
        if bounded:
            assert int(bounded[2]) <= int(bounded[3])
        known = float(bounded[1]) if bounded else 0.0
        assert abs(known + float(unknown[1]) - dispatched) <= 0.11, (first, dispatched)
        expect(forecast).to_contain_text(f"Snapshot at tick {save['clock']['tick']}")
        assert game.call("save") == before
        game.load(save)
        game.call("inspect", building["x"], building["y"])
        forecast.locator("summary").press("Enter")
        expect(forecast).to_have_text(first, use_inner_text=True)
        assert game.call("save") == before
        print(f"LOG05_INPUT_STOCK_PASS {width}x{height}: {firm['id']} has {units} units in transit")


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
