"""Check a real delivery in the packaged game's firm inspector at two window sizes."""

from playwright.sync_api import expect

from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        for _ in range(100):
            game.call("step", 5)
            save = game.save()
            economy = save["economyDomain"]
            firms = {f["id"]: f for f in economy["firms"]["firms"] if f["status"] in ("operating", "distressed")}
            cargo = [v["shipment"] for v in economy["freightVehicles"]["vehicles"]]
            incoming = next((s for s in cargo if s["destinationKind"] == "firm" and s["destinationId"] in firms), None)
            if incoming:
                break
        else:
            raise AssertionError("No firm-bound freight appeared during 500 ticks")
        firm = firms[incoming["destinationId"]]
        building = next(b for b in save["buildings"]["items"] if b["id"] == firm["buildingId"])
        commodity = incoming["commodity"]
        stock = next(s["record"] for s in economy["inventories"]["records"]
                     if s["firmId"] == firm["id"] and s["commodity"] == commodity)
        units = sum(s["quantity"] for s in cargo
                    if s["destinationId"] == firm["id"] and s["commodity"] == commodity)
        # Exact integer quantities for the inspected target and residual shortage.
        stock["onHand"] = 2.0
        stock["targetStock"] = 2.0 + units + 4.0
        game.load(save)
        before = game.call("save")
        game.call("inspect", building["x"], building["y"])
        inspector = game.page.locator("#inspector-content")
        for text in ("Stock outlook", "2.0 on hand", "in transit", "awaiting dispatch", "4.0 units short of target"):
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
