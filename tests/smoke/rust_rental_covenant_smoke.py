"""Play the municipal rental covenant through the packaged Inspector and bill calendar."""

from decimal import Decimal, ROUND_HALF_UP

from playwright.sync_api import expect

from rust_game import open_game


def rental(game):
    for _ in range(60):
        city = game.save()
        priced = {
            (int(p["x"]), int(p["y"])): p
            for p in city["homePrices"]["buildings"]
        }
        for household in city["residents"]["households"]:
            name = household.get("buildingId")
            if household["tenure"] != "renter" or not name:
                continue
            x, y = map(int, name.split(":")[-1].split(","))
            price = priced.get((x, y))
            if price and price["rent"] > 1:
                return city, x, y, price
        game.step(25)
    raise AssertionError("Living City has no priced private rental")


def cents(dollars):
    return int((Decimal(str(dollars)) * 100).quantize(Decimal(1), rounding=ROUND_HALF_UP))


def quote_at(city, x, y):
    return next(p for p in city["homePrices"]["buildings"] if p["x"] == x and p["y"] == y)


def run(game):
    game.call("setSpeed", 0)
    city, x, y, offer = rental(game)
    page = game.page
    panel = page.get_by_role("region", name="Municipal rental covenant")
    action = page.get_by_role("button", name="Apply rental covenant")
    term = panel.get_by_label("Covenant term")
    game.call("inspect", x, y)
    expect(panel).to_be_visible()
    expect(action).to_be_visible()
    expect(term).to_have_value("3")
    gross = cents(min(offer["rent"], offer.get("mostRent", offer["rent"])))
    ceiling = gross * 90 // 100
    start = game.state()["tick"]
    expiry = (start // 50 + 3) * 50 + 6
    before = game.save()
    action.focus()
    page.keyboard.press("Enter")
    expect(panel.get_by_test_id("rental-covenant-status")).to_contain_text("Active")
    expect(panel.get_by_test_id("rental-covenant-status")).to_contain_text(str(expiry))
    expect(action).to_have_count(0)
    expect(page.get_by_role("heading", name="Municipal rental covenant")).to_be_focused()
    after = game.save()
    records = after["rentCovenants"]
    assert len(records) == 1
    assert records[0]["grossCents"] == gross and records[0]["months"] == 3
    assert records[0]["signedTick"] == start
    assert cents(quote_at(after, x, y)["mostRent"]) == ceiling
    assert before["treasury"] == after["treasury"], "covenant moved treasury cash"
    game.load(after)
    game.call("inspect", x, y)
    expect(panel.get_by_test_id("rental-covenant-status")).to_contain_text("Active")
    assert game.save() == after
    game.step(expiry - game.state()["tick"] - 1)
    assert game.save()["rentCovenants"] == records
    game.step(1)
    assert not game.save().get("rentCovenants")
    game.call("inspect", x, y)
    expect(action).to_be_visible()
    term.select_option("6")
    action.click()
    renewed = game.save()["rentCovenants"][0]
    assert renewed["months"] == 6 and renewed["signedTick"] == expiry
    print(f"RENT_COVENANT_PASS: {gross}→{ceiling} cents, expiry={expiry}, renewed 6 months, exact reload")


if __name__ == "__main__":
    for width, height in [(1600, 1000), (1024, 650)]:
        with open_game(width, height, start="play-living") as game:
            run(game)
