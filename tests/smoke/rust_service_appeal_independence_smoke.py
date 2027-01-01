"""The civic coverage audit must not interfere with a paid administrative appeal."""
from playwright.sync_api import expect

from rust_game import open_game
from rust_service_reach_smoke import rows


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        page.get_by_test_id("tab-budget").click()
        page.get_by_test_id("profit-tax").select_option("0.2")
        game.step(250 - game.save()["clock"]["tick"])
        before = game.save()
        assert before["appeals"]["open"]["until"] == 350
        count = sum(len(household["people"])
                    for household in before["residents"]["households"])
        assert count > 0

        def sample():
            page.get_by_test_id("tab-city").click()
            page.get_by_test_id("service-reach-department").select_option("3")
            page.get_by_test_id("sample-service-reach").click()
            result = page.get_by_test_id("service-reach-audit")
            expect(result).to_contain_text("Service reach: healthcare at tick 250.")
            partition = rows(result)
            assert partition[0][0] == count
            return partition

        partition = sample()
        assert game.save() == before
        page.get_by_test_id("tab-economy").click()
        action = page.get_by_test_id("appeal-continuance")
        expect(action).to_be_enabled()
        action.press("Space")
        paid = game.save()
        assert paid["appeals"]["open"]["continued"] is True
        assert paid["appeals"]["open"]["until"] == 400
        assert paid["treasury"]["balance"] == before["treasury"]["balance"] - 250
        assert sample() == partition
        assert game.save() == paid
        game.step(50)
        continued = game.save()

        game.load(paid)
        expect(page.get_by_test_id("service-reach-audit")).to_contain_text(
            "No snapshot sampled yet."
        )
        page.get_by_test_id("tab-economy").click()
        expect(action).to_be_disabled()
        expect(page.get_by_test_id("appeal-continuance-status")).to_contain_text(
            "Already continued. Answer by tick 400"
        )
        assert sample() == partition
        assert game.save() == paid
        game.step(50)
        assert game.save() == continued
        print("SOC03_LAW06_INDEPENDENCE_PASS", width, height, count,
              "250 paid, 400 deadline, unchanged audit and exact continuation",
              flush=True)


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
