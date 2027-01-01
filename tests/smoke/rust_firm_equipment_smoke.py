"""Exercise an actual manufacturer's equipment purchase in the distributed game."""

from playwright.sync_api import expect

from rust_game import open_game


def manufacturer(game):
    for _ in range(60):
        city = game.save()
        accounts = {account["firmId"] for account in city["firmAccounts"]["accounts"]}
        for firm in city["economyDomain"]["firms"]["firms"]:
            if (
                firm["id"] in accounts
                and firm["archetype"] in {"light_manufacturing", "assembly_manufacturing"}
                and firm["status"] in {"operating", "distressed"}
            ):
                return city, firm
        game.step(25)
    raise AssertionError("Living City did not open a manufacturer")


def account(city, firm_id):
    return next(a for a in city["firmAccounts"]["accounts"] if a["firmId"] == firm_id)


def set_cash(city, firm_id, cents):
    cash = account(city, firm_id)
    change = cents - cash["cash"]
    city["firmAccounts"]["balances"]["region"] -= change
    cash["cash"] = cents
    flows = city["economyDomain"]["sectors"]["open"][cash["sector"]]["flows"]
    if change >= 0:
        flows["earned"] += change
    else:
        flows["spent"] -= change


def run(game):
    game.call("setSpeed", 0)
    city, firm = manufacturer(game)
    firm_id = firm["id"]
    x, y = map(int, firm["buildingId"].split(":")[-1].split(","))
    page = game.page
    panel = page.get_by_role("region", name="Factory equipment")
    button = page.get_by_role("button", name="Buy equipment with firm cash")
    installed = page.get_by_test_id("firm-equipment-installed")

    set_cash(city, firm_id, 0)
    game.load(city)
    first = game.call("save")
    game.call("inspect", x, y)
    expect(panel).to_contain_text("cannot pay and keep its base payroll reserve")
    expect(button).to_have_count(0)
    assert game.call("save") == first

    set_cash(city, firm_id, 50_000)
    game.load(city)
    game.call("inspect", x, y)
    first = game.save()
    expect(button).to_be_visible()
    button.focus()
    page.keyboard.press("Enter")
    expect(installed).to_contain_text("+25% rated output")
    expect(installed).to_contain_text("Productive shifts remaining: 20 of 20")
    expect(page.get_by_role("heading", name="Factory equipment")).to_be_focused()
    expect(button).to_have_count(0)
    after = game.save()
    assert after["clock"] == first["clock"]
    assert after["treasury"] == first["treasury"]
    a, b = account(first, firm_id), account(after, firm_id)
    cost = a["cash"] - b["cash"]
    assert cost > 0 and a["last"] == b["last"] and a["debt"] == b["debt"]
    old, new = first["firmAccounts"], after["firmAccounts"]
    assert new["balances"]["region"] - old["balances"]["region"] == cost
    assert new["flows"]["capex"] - old["flows"]["capex"] == cost
    assert a.get("equipment") == b.get("equipment")
    sector = a["sector"]
    before_book = first["economyDomain"]["sectors"]["open"][sector]
    after_book = after["economyDomain"]["sectors"]["open"][sector]
    before_book["flows"]["spent"] += cost
    assert before_book == after_book

    game.load(after)
    game.call("inspect", x, y)
    expect(installed).to_contain_text("Productive shifts remaining: 20 of 20")
    assert game.save() == after
    return cost


if __name__ == "__main__":
    for width, height in [(1600, 1000), (1024, 650)]:
        with open_game(width, height, start="play-living") as game:
            cost = run(game)
        print(f"FIRM_EQUIPMENT_PASS {width}x{height}: {cost} cents, keyboard, ledger, exact reload")
