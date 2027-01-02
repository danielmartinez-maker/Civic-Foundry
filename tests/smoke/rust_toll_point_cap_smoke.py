"""TRN-05-TDM: actual individual toll price, collection, history and reload."""
from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        page = game.page
        for _ in range(120):
            city = game.save()
            vehicles = city["traffic"]["vehicles"]
            if vehicles:
                break
            game.call("step", 5)
        else:
            raise AssertionError("No actual private cars in the living city")
        car = next(v for v in vehicles if v["travelerWeight"] > 0)
        destination = car["edgeIds"][car["currentEdgeIndex"]].split(">n:")[-1]
        x, y = map(int, destination.split(","))
        assert (x, y) in {(r["x"], r["y"]) for r in city["roads"]["cells"]}
        game.use("toll-point", (x, y))
        page.get_by_test_id("tab-city").click()
        rate = page.get_by_test_id("toll-rate")
        mode = page.get_by_test_id("toll-mode")
        rate.select_option("5")
        mode.select_option("traffic")
        game.call("inspect", x, y)
        cap = page.get_by_test_id("toll-point-cap-status")
        field = page.get_by_test_id("toll-point-max-cents")
        apply = page.get_by_test_id("apply-toll-point-cap")
        clear = page.get_by_test_id("clear-toll-point-cap")
        tolls = lambda s: s["transportation3R"]["tolls"]
        expect(cap).to_contain_text("Uncapped")
        expect(clear).to_be_disabled()
        uncapped = game.save()
        assert "pointCaps" not in tolls(uncapped)
        assert tolls(uncapped)["collected"] == 0

        field.fill("4001")
        apply.press("Enter")
        expect(page.locator("#notification")).to_contain_text("0 to 4000")
        assert game.save() == uncapped

        field.fill("100")
        apply.press("Enter")
        expect(cap).to_contain_text("Maximum $1")
        expect(page.locator("#inspector-content")).to_contain_text("each traveler in a car pays $1")
        expect(field).to_be_focused()
        capped = game.save()
        assert tolls(capped)["pointCaps"] == [{"point": destination, "maxCents": 100}]
        assert capped["clock"] == uncapped["clock"]
        assert capped["treasury"] == uncapped["treasury"]

        undo, redo = page.get_by_test_id("undo"), page.get_by_test_id("redo")
        expect(undo).to_have_attribute("aria-label", "Undo Toll point maximum (Ctrl+Z)")
        undo.click()
        assert game.save() == uncapped
        redo.click()
        assert game.save() == capped
        game.call("inspect", x, y)
        expect(field).to_have_value("100")

        def measure():
            paid = 0.0
            for _ in range(2):
                game.step(50)
                s = game.save()
                paid += s["economy"]["lastSettlement"].get("tollRevenue", 0)
            return paid + tolls(s)["collected"], s

        # All directions here are capped below the minimum traffic-scaled $2.50,
        # so actual routes and payments must match a $1 fixed-price reference.
        revenue, future = measure()
        assert revenue > 0, "the cap must be exercised by actual private car traffic"
        game.load(capped)
        game.call("inspect", x, y)
        expect(cap).to_contain_text("Maximum $1")
        repeat, again = measure()
        assert repeat == revenue and again == future

        game.load(uncapped)
        if not mode.is_visible():
            page.get_by_test_id("tab-city").click()
        rate.select_option("1")
        mode.select_option("fixed")
        reference_paid, reference = measure()
        assert reference_paid == revenue, (reference_paid, revenue)
        assert reference["traffic"] == future["traffic"]
        assert reference["treasury"] == future["treasury"]

        game.load(capped)
        game.call("inspect", x, y)
        field.fill("0")
        apply.click()
        expect(cap).to_contain_text("Maximum $0")
        assert tolls(game.save())["pointCaps"][0]["maxCents"] == 0
        free_paid, _ = measure()
        assert free_paid == 0, free_paid

        game.load(capped)
        game.call("inspect", x, y)
        clear.click()
        assert "pointCaps" not in tolls(game.save())
        expect(cap).to_contain_text("Uncapped")
        assert tolls(game.save())["rate"] == 5
        game.load(capped)
        game.use("toll-point", (x, y))
        assert "pointCaps" not in tolls(game.save())
        game.call("inspect", x, y)
        expect(page.get_by_test_id("toll-point-cap")).to_have_count(0)
        game.use("toll-point", (x, y))
        game.call("inspect", x, y)
        expect(cap).to_contain_text("Uncapped")
        print(f"TRN05_POINT_CAP_PASS {width}x{height}: actual capped revenue ${revenue:.2f}, fixed reference equal, explicit free, exact replay")


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
