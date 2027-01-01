"""Exercise real college learning, settings, equipment and whole-city history together."""

from playwright.sync_api import expect

from rust_firm_equipment_smoke import account, set_cash
from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        game.use("college", (50, 40))
        game.call("inspect", 50, 40)
        page = game.page
        research = page.get_by_test_id("research-effort")
        research.select_option("Leading")
        page.get_by_test_id("research-fund").click()
        game.step(300)
        economy = page.get_by_test_id("tab-economy")
        promote = page.get_by_test_id("promoted-trade")
        # The undo button can also contain the setting label after a history restore.
        warehouse = page.get_by_test_id("warehouse-admission")
        status = page.get_by_test_id("promoted-status")
        history = page.get_by_role("button", name="Action history", exact=True)
        dialog = page.get_by_role("dialog", name="Action history")

        def show_economy():
            if not promote.is_visible():
                economy.click()

        def restore(label):
            history.click()
            expect(dialog).to_be_visible()
            dialog.get_by_role("button", name=label, exact=False).click()
            expect(dialog).to_be_hidden()

        show_economy()
        promote.select_option("0")  # Food processing in the verified populated-city fixture.
        expect(status).to_contain_text("College partnership active:")
        expect(warehouse).to_have_value("unrestricted")

        # Use the real, staffed, nearby trade member and existing balanced account
        # fixture; capital is transferred from region cash, never minted by this test.
        city = game.save()
        accounts = {a["firmId"]: a for a in city["firmAccounts"]["accounts"]}
        buildings = {b["id"]: b for b in city["buildings"]["items"]}
        firm = next(
            f for f in city["economyDomain"]["firms"]["firms"]
            if f["id"] in accounts
            and accounts[f["id"]]["sector"] == "food_processing"
            and f["status"] in {"operating", "distressed"}
            and f["filledJobs"] > 0
            and f["archetype"] in {"light_manufacturing", "assembly_manufacturing"}
            and (buildings[f["buildingId"]]["x"] - 50) ** 2
            + (buildings[f["buildingId"]]["y"] - 40) ** 2 < 100
        )
        firm_id = firm["id"]
        b = buildings[firm["buildingId"]]
        x, y = b["x"], b["y"]
        set_cash(city, firm_id, 50_000)
        game.load(city)
        show_economy()
        active = status.inner_text()
        assert "College partnership active:" in active
        base = game.save()

        warehouse.select_option("shelfSpace")
        limited = game.save()
        assert limited["economyDomain"]["freightVehicles"]["warehouseAdmission"] == "shelfSpace"
        expect(status).to_have_text(active)
        game.call("inspect", x, y)
        buy = page.get_by_role("button", name="Buy equipment with firm cash")
        installed = page.get_by_test_id("firm-equipment-installed")
        expect(buy).to_be_visible()
        buy.focus()
        page.keyboard.press("Enter")
        expect(installed).to_contain_text("Productive shifts remaining: 20 of 20")
        bought = game.save()
        cents = account(limited, firm_id)["cash"] - account(bought, firm_id)["cash"]
        assert cents > 0
        old, new = limited["firmAccounts"], bought["firmAccounts"]
        assert bought["treasury"] == limited["treasury"]
        assert new["balances"]["region"] - old["balances"]["region"] == cents
        assert new["flows"]["capex"] - old["flows"]["capex"] == cents
        sector = account(bought, firm_id)["sector"]
        old_spent = limited["economyDomain"]["sectors"]["open"][sector]["flows"]["spent"]
        new_spent = bought["economyDomain"]["sectors"]["open"][sector]["flows"]["spent"]
        assert new_spent - old_spent == cents

        # One settlement interval runs the actual production, shelf holds and
        # specialties owners. History must restore the resulting whole state.
        game.step(50)
        show_economy()
        expect(status).to_contain_text("College partnership active:")
        worked = game.save()
        promote.select_option("none")
        withdrawn = game.save()
        expect(status).to_contain_text("promotes no trade")

        restore("Undo through Factory equipment purchase")
        assert game.save() == limited, "did not restore the pre-purchase whole-city checkpoint"
        show_economy()
        expect(promote).to_have_value("0")
        expect(warehouse).to_have_value("shelfSpace")
        expect(status).to_have_text(active)
        game.call("inspect", x, y)
        expect(buy).to_be_visible()
        expect(installed).to_have_count(0)

        restore("Undo through Warehouse receiving capacity")
        assert game.save() == base
        show_economy()
        expect(warehouse).to_have_value("unrestricted")
        expect(promote).to_have_value("0")
        expect(status).to_have_text(active)

        restore("Redo through Factory equipment purchase")
        assert game.save() == worked, "redo omitted the real production/learning interval"
        show_economy()
        expect(warehouse).to_have_value("shelfSpace")
        expect(promote).to_have_value("0")
        expect(status).to_contain_text("College partnership active:")

        restore("Redo through The trade to promote")
        assert game.save() == withdrawn
        show_economy()
        expect(promote).to_have_value("none")
        expect(warehouse).to_have_value("shelfSpace")
        expect(status).to_contain_text("promotes no trade")

        # Reload the active checkpoint and prove a further 50 ticks continue identically.
        game.load(worked)
        show_economy()
        expect(promote).to_have_value("0")
        expect(warehouse).to_have_value("shelfSpace")
        expect(status).to_contain_text("College partnership active:")
        game.step(50)
        continued = game.save()
        game.load(worked)
        game.step(50)
        assert game.save() == continued
        print(f"IDN_UX_ECO_HISTORY_PASS {width}x{height}: {firm_id}, {cents} cents", flush=True)


if __name__ == "__main__":
    for dimensions in ((1600, 1000), (1024, 650)):
        check(*dimensions)
