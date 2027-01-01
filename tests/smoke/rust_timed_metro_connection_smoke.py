"""Actual receiving metro waits just enough for seven real in-flight transfer riders."""

from playwright.sync_api import expect
from rust_game import open_game


def run(game):
    page = game.page
    game.open_plain(40, 24, seed=41167, funds=300_000)
    game.call("setSpeed", 0)
    game.use("road-local", (3, 9), (30, 9))
    places = [(5, 8), (9, 8), (13, 8)]
    for place in places:
        game.use("transit-metro-station", place)
    stops = game.save()["transit"]["network"]["stops"]
    a, b, c = [
        next(stop["id"] for stop in stops if (stop["x"], stop["y"]) == place)
        for place in places
    ]
    cap = page.get_by_test_id("transit-connection-hold")
    apply = page.get_by_test_id("apply-transit-connection-hold")
    status = page.get_by_test_id("transit-connection-hold-status")

    def tab():
        if not cap.is_visible():
            page.get_by_test_id("tab-transit").click()

    def select_line(number):
        tab()
        page.get_by_test_id("transit-line").select_option(number)

    tab()
    for name, origin, destination, fare, enabled in [
        ("Feeder", a, b, "4", True), ("Receiver", b, c, "6", False)
    ]:
        page.get_by_test_id("transit-mode").select_option("metro")
        page.get_by_test_id("transit-name").fill(name)
        page.get_by_test_id("create-transit-line").click()
        page.get_by_test_id("transit-origin").select_option(origin)
        page.get_by_test_id("transit-destination").select_option(destination)
        page.get_by_test_id("set-transit-route").click()
        page.get_by_test_id("dig-metro-tunnels").click()
        page.get_by_test_id("transit-headway").fill("100")
        page.get_by_test_id("transit-fare").fill(fare)
        page.get_by_test_id("transit-fleet").fill("1")
        page.get_by_test_id("transit-enabled").set_checked(enabled)
        page.get_by_test_id("apply-transit-config").click()
    network = game.save()["transit"]["network"]
    first, second = [next(line["id"] for line in network["lines"] if line["name"] == name)
                     for name in ["Feeder", "Receiver"]]
    assert all("connectionHoldTicks" not in line for line in network["lines"])
    page.get_by_test_id("integrated-fares-toggle").click()
    seed = game.save()
    seed["transit"]["mobility"]["passengers"]["queues"] = [{
        "stopId": a, "lineId": first, "directionKey": "forward",
        "cohorts": [{
            "id": "connection-proof", "personTripId": "connection-proof", "travelerWeight": 7.0,
            "destinationRoadNodeId": "n:13,9", "enqueuedTick": seed["clock"]["tick"],
            "lineId": first, "directionKey": "forward", "boardingStopId": a,
            "alightingStopId": b, "transferLegs": [{
                "lineId": second, "directionKey": "forward", "boardingStopId": b, "alightingStopId": c
            }]
        }]
    }]
    game.load(seed)

    def mobility(save):
        return save["transit"]["mobility"]

    def vehicles(save):
        return mobility(save)["vehicles"]["vehicles"]

    def ledger(save, line):
        return next(l for l in mobility(save)["operations"]["lines"] if l["lineId"] == line)

    def schedule(save, line):
        return next(l for l in save["transitFleet"]["schedules"] if l["lineId"] == line)

    inflight = None
    for _ in range(35):
        game.step(1)
        saved = game.save()
        if any(v["lineId"] == first and v["state"] == "moving"
               and v["dedicatedRemainingTicks"] == 20 and len(v["onboard"]) == 1
               for v in vehicles(saved)):
            inflight = saved
            break
    assert inflight is not None
    assert ledger(inflight, first)["fareRevenue"] == 28

    for limit, extension, boarded in [(0, 0, 0), (5, 0, 0), (10, 8, 7)]:
        game.load(inflight)
        select_line(second)
        expect(cap).to_be_enabled()
        expect(cap).to_have_value("0")
        cap.select_option(str(limit))
        apply.focus()
        page.keyboard.press("Enter")
        expect(cap).to_have_value(str(limit))
        line = next(l for l in game.save()["transit"]["network"]["lines"] if l["id"] == second)
        assert line.get("connectionHoldTicks", 0) == limit
        page.get_by_test_id("transit-enabled").check()
        page.get_by_test_id("apply-transit-config").click()
        game.step(1)
        held = game.save()
        assert schedule(held, second)["holdTicks"] == extension
        assert schedule(held, second).get("connectionHoldTicks", 0) == extension
        receiver = next(v for v in vehicles(held) if v["lineId"] == second)
        assert receiver["dwellRemainingTicks"] == 11 + extension
        game.load(held)
        assert game.save() == held
        select_line(second)
        expect(cap).to_have_value(str(limit))
        expect(status).to_contain_text(f"{extension} extra ticks allocated")
        game.step(25)
        result = game.save()
        assert ledger(result, first)["fareRevenue"] == 28
        assert ledger(result, second)["boardings"] == boarded
        assert ledger(result, second)["fareRevenue"] == boarded * 3
        assert schedule(result, second).get("connectionHoldTicks", 0) == extension
        queued = [r for q in mobility(result)["passengers"]["queues"] for r in q["cohorts"]
                  if r["personTripId"] == "connection-proof"]
        aboard = [r for v in vehicles(result) for r in v["onboard"]
                  if r["personTripId"] == "connection-proof"]
        assert sum(r["travelerWeight"] for r in queued + aboard) == 7
        if extension:
            game.step(40)
            assert ledger(game.save(), second)["completedPassengerWeight"] == 7
            page.get_by_test_id("inspect-transit-line").click()
            expect(page.locator("#inspector-content")).to_contain_text("Up to 10 extra ticks per arrival · 8 extra ticks allocated.")
    page.get_by_test_id("transit-mode").select_option("bus")
    page.get_by_test_id("transit-name").fill("No metro hold")
    page.get_by_test_id("create-transit-line").click()
    expect(cap).to_be_disabled()
    expect(apply).to_be_disabled()
    expect(status).to_contain_text("metro receiving line")


if __name__ == "__main__":
    for width, height in [(1600, 1000), (1024, 650)]:
        with open_game(width, height) as game:
            run(game)
        print(f"TIMED_METRO_CONNECTION_PASS {width}x{height}: 0/5 miss, 10 holds 8 ticks, seven riders and exact $28/$21; save/reload and surface refusal.")
