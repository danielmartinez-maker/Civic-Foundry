"""Exercise Housing's read-only mortgage report in the distributed game."""
from decimal import Decimal

from playwright.sync_api import expect

from rust_game import open_game


def with_book(city):
    """Seed two valid loans in one priced building and one unpriced loan."""
    price = city["homePrices"]["buildings"][0]
    home = f"building:lot:{int(price['x'])},{int(price['y'])}"
    buildings = {(it["x"], it["y"]) for it in city["buildings"]["items"]}
    x = next(x for x in range(8) if (x, 0) not in buildings)
    records = [(home, "lower", 100_000_000), (home, "middle", 100_000),
               (f"building:lot:{x},0", "upper", 3_000_000)]
    book = city["mortgages"]
    assert not book["loans"]
    for name, band, cents in records:
        book["loans"].append({
            "loanId": f"mortgage:{book['nextLoan']}", "buildingId": name, "band": band,
            "principal": cents, "balance": cents, "rate": 45_000,
            "payment": cents // 100, "originatedTick": 1, "monthsPaid": 0,
        })
        book["nextLoan"] += 1
        book["originated"] += 1
        book["originatedVolume"] += cents
        city["realEstate"]["balances"]["households"] += cents
        city["realEstate"]["balances"]["lenders"] -= cents
    return city


def open_housing(page):
    """Housing is a toggle, not an unconditional navigation button."""
    tab = page.get_by_test_id("tab-housing")
    if tab.get_attribute("aria-expanded") != "true":
        tab.click()
    expect(tab).to_have_attribute("aria-expanded", "true")
    expect(page.get_by_label("Appraisal scenario")).to_be_visible()


def check(game):
    game.call("setSpeed", 0)
    clean = game.save()
    page = game.page
    open_housing(page)
    case = page.get_by_label("Appraisal scenario")
    result = page.get_by_test_id("mortgage-stress-results")
    expect(case).to_have_value("off")
    case.select_option("current")
    expect(result).to_contain_text("No outstanding residential mortgages")
    seeded = with_book(clean)
    game.load(seeded)
    game.call("setSpeed", 0)
    open_housing(page)
    # A city replacement while Housing is open must refresh the same view.
    expect(result).to_contain_text("$1,031,000.00")
    expect(case).to_have_value("current")
    before = game.call("save")
    citywide = result.locator(".economy-grid").first
    shortfalls = []
    for scenario in ["current", "down10", "down20"]:
        case.select_option(scenario)
        expect(citywide).to_contain_text("2 of 3")
        expect(citywide).to_contain_text("$1,031,000.00")
        expect(citywide).to_contain_text("$30,000.00")
        expect(result).to_contain_text("Upper-income borrowers")
        unpriced = result.locator(".economy-grid").last
        expect(unpriced).to_contain_text("Unavailable")
        shortfall = citywide.locator(".economy-row").filter(has_text="Collateral shortfall")
        shortfalls.append(Decimal(shortfall.locator("strong").inner_text()[1:].replace(",", "")))
    assert 0 < shortfalls[0] < shortfalls[1] < shortfalls[2], shortfalls
    assert before == game.call("save"), "a UI-only price scenario modified the save"
    shown = result.inner_text()
    game.load(game.save())
    game.call("setSpeed", 0)
    open_housing(page)
    expect(case).to_have_value("down20")
    expect(result).to_contain_text("$1,031,000.00")
    assert result.inner_text() == shown
    case.select_option("off")
    expect(result).to_be_empty()
    print("MORTGAGE_COLLATERAL", page.viewport_size, [str(n) for n in shortfalls])


if __name__ == "__main__":
    for width, height in [(1600, 1000), (1024, 650)]:
        with open_game(width=width, height=height, start="play-living") as game:
            check(game)
