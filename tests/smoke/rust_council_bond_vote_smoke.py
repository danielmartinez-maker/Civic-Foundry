"""Play a council motion after a lost election and verify authorization/reload."""
from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-city").click()
        offer = page.get_by_test_id("council-bond-vote-status")
        call = page.get_by_test_id("council-bond-vote")
        expect(offer).to_contain_text("No elected council is restricting new bonds")
        expect(call).to_be_disabled()
        game.step(1200 - game.save()["clock"]["tick"])
        save = game.save()
        save["elections"][0].update(votesFor=40, votesAgainst=60, taxLimit={"residential":0.1, "commercial":0.1, "industrial":0.1})
        save.pop("councilLeader", None)
        game.load(save)
        if not offer.is_visible():
            page.get_by_test_id("tab-city").click()
        expect(call).to_be_enabled()
        expect(offer).to_contain_text("3 mayor-aligned, 6 opposition")
        before = game.save()
        call.press("Space")
        after = game.save()
        poll = after["councilBondVote"]
        assert poll["tick"] == before["clock"]["tick"]
        assert poll["yes"] + poll["no"] <= poll["eligible"]
        assert after["treasury"] == before["treasury"] and after.get("bonds") == before.get("bonds")
        seats = (2 * 6 * poll["yes"] + poll["yes"] + poll["no"] - 1) // (2 * (poll["yes"] + poll["no"])) + 3
        passed = seats >= 5
        expect(offer).to_contain_text(f"{seats} yes, {9-seats} no")
        expect(offer).to_contain_text("Passed" if passed else "Rejected")
        expect(call).to_be_disabled()
        game.load(after)
        if not offer.is_visible():
            page.get_by_test_id("tab-city").click()
        expect(call).to_be_disabled()
        expect(offer).to_contain_text(f"{seats} yes, {9-seats} no")
        assert game.save()["councilBondVote"] == poll
        page.get_by_test_id("tab-budget").click()
        debt = page.get_by_test_id("bond-offer")
        if passed:
            expect(debt).not_to_contain_text("council allows no new debt")
        else:
            expect(debt).to_contain_text("council allows no new debt")
        print(f"POL03_COUNCIL_PASS {width}x{height}: {seats}- {9-seats}")


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
