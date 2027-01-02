from __future__ import annotations

from playwright.sync_api import expect

from rust_game import open_game


def bridge_span_check(width: int, height: int) -> None:
    with open_game(width, height, start="play-valley") as game:
        page = game.page
        # Inspect the actual prebuilt road through Mountain Valley, not fabricated terrain.
        paused = game.save()
        paused["clock"]["speed"] = 0
        game.load(paused)
        road_cells = game.save()["roads"]["cells"]
        assert all(r["x"] == int(r["x"]) and r["y"] == int(r["y"]) for r in road_cells)
        # Saved roads use f64 coordinates, but canonical segment identifiers use integer cells.
        road = sorted((int(r["x"]), int(r["y"])) for r in road_cells)
        water = []
        for x, y in road:
            game.call("inspect", x, y)
            if "Bridge over water" in page.locator("#inspector-content").inner_text():
                water.append((x, y))
        assert water, "Mountain Valley must contain a live bridge"
        # Discover a connected deck component along the real prebuilt vertical road.
        x, y = water[0]
        span = {(x, y)}
        while (x, y + 1) in water:
            y += 1
            span.add((x, y))
        assert 0 < len(span) <= 32
        links = [(a, b) for a, b in zip(road, road[1:])
                 if a[0] == b[0] and b[1] == a[1] + 1]
        affected = [(a, b) for a, b in links if a in span or b in span]
        unrelated = next((a, b) for a, b in links if a not in water and b not in water)
        assert affected and unrelated not in affected
        def entry(pair, wear):
            a, b = pair
            return {"segmentId": f"s:legacy:{a[0]},{a[1]}>{b[0]},{b[1]}",
                    "wearBasisPoints": wear}
        before = game.save()
        before["pavementWear"] = sorted(
            [entry(pair, 101) for pair in affected] + [entry(unrelated, 700)],
            key=lambda r: r["segmentId"])
        game.load(before)
        old = game.save()
        game.call("inspect", *min(span))
        panel = page.get_by_test_id("bridge-upkeep")
        button = page.get_by_test_id("resurface-bridge-span")
        expected = 11 * len(affected)
        expect(panel).to_contain_text(f"{len(span)} deck cells")
        expect(button).to_have_text(f"Repair bridge span for ${expected}")
        # Tampered stale quote must not charge or mutate wear.
        original = button.get_attribute("data-quote")
        button.evaluate("(el) => el.setAttribute('data-quote', 'stale')")
        button.press("Enter")
        expect(page.locator("#notification")).to_contain_text("changed")
        assert game.save() == old
        expect(button).to_have_attribute("data-quote", original)
        button.press("Enter")
        after = game.save()
        assert after["treasury"]["balance"] == old["treasury"]["balance"] - expected
        assert after["pavementWear"] == [entry(unrelated, 700)]
        expect(panel).to_contain_text("100.0%")
        expect(button).to_have_count(0)
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == old
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == after
        game.load(after)
        assert game.save() == after
        game.call("inspect", *unrelated[0])
        expect(page.get_by_test_id("bridge-upkeep")).to_have_count(0)
    print(f"BLD06_BRIDGE_UPKEEP_PASS {width}x{height}")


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
        bridge_span_check(width, height)


if __name__ == "__main__":
    main()
