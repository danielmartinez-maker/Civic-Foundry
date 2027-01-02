"""IDN-05: the actual in-flight business network, independent of the save."""
from collections import Counter, defaultdict
from playwright.sync_api import expect
from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        for _ in range(100):
            game.step(5)
            saved = game.save()
            vehicles = saved["economyDomain"]["freightVehicles"]["vehicles"]
            if vehicles:
                break
        else:
            raise AssertionError("Real freight did not appear")
        page = game.page
        page.get_by_test_id("tab-economy").click()
        result = page.get_by_test_id("business-network-result")
        button = page.get_by_test_id("sample-business-network")
        expect(result).to_contain_text("No snapshot sampled yet.")
        button.focus()
        page.keyboard.press("Enter")
        expect(result).to_contain_text(f"Snapshot at tick {saved['clock']['tick']}")
        assert game.save() == saved

        goods = Counter(v["shipment"]["commodity"] for v in vehicles)
        econ = saved["economyDomain"]
        open_firms = {f["id"] for f in econ["firms"]["firms"] if f["status"] in ("operating", "distressed")}
        gateways = {g["id"] for g in econ["trade"]["gateways"]}
        categories = defaultdict(Counter)
        for vehicle in vehicles:
            cargo = vehicle["shipment"]
            a, b = cargo["originId"], cargo["destinationId"]
            if a in open_firms and b in open_firms and a != b:
                category = "Local trade in flight"
            elif a in gateways and b in open_firms:
                category = "Imports in flight"
            elif a in open_firms and b in gateways:
                category = "Exports in flight"
            else:
                category = "Other/unresolved cargo"
            categories[cargo["commodity"]][category] += 1
        for commodity, count in goods.items():
            row = result.locator(f'[data-network-good="{commodity}"]')
            expect(row).to_have_attribute("data-trucks", str(count))
            for title in ("Local trade in flight", "Imports in flight", "Exports in flight", "Other/unresolved cargo"):
                label = row.locator(".economy-row").filter(has_text=title)
                expect(label.locator("strong")).to_contain_text(f"{categories[commodity][title]} trucks")
        snapshot = result.inner_text()
        # LOG04 is a real typed setting. It must not reclassify assigned cargo merely
        # because future full-bay behaviour changes. Undo and redo clear stale samples.
        policy = page.get_by_test_id("loading-overflow")
        expect(policy).to_have_value("streetFallback")
        policy.select_option("returnAndRetry")
        opted = game.save()
        assert opted["economyDomain"]["freightVehicles"]["vehicles"] == vehicles
        assert opted["economyDomain"]["orders"] == econ["orders"]
        button.click()
        assert result.inner_text() == snapshot
        assert game.save() == opted
        page.get_by_test_id("undo").click()
        expect(result).to_contain_text("No snapshot sampled yet.")
        assert game.save() == saved
        button.click()
        assert result.inner_text() == snapshot
        page.get_by_test_id("redo").click()
        expect(result).to_contain_text("No snapshot sampled yet.")
        assert game.save() == opted
        game.load(saved)
        if not button.is_visible():
            page.get_by_test_id("tab-economy").click()
        expect(result).to_contain_text("No snapshot sampled yet.")
        button.click()
        assert result.inner_text() == snapshot
        assert game.save() == saved

        game.step(100)
        next_save = game.save()
        button.click()
        expect(result).to_contain_text(f"Snapshot at tick {next_save['clock']['tick']}")
        assert game.save() == next_save
        game.load(saved)
        game.step(100)
        assert game.save() == next_save
        print(f"IDN05_BUSINESS_NETWORK_PASS {width}x{height}: {len(vehicles)} actual cargo trucks, exact load and replay")


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
