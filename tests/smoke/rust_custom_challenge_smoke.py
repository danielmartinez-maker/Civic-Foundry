"""Author and play a custom challenge using the actual City Goals controls."""
from playwright.sync_api import expect
from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        before = game.save()
        assert "customChallenge" not in before
        page.get_by_test_id("tab-city").click()
        challenge = page.get_by_test_id("custom-challenge")
        expect(challenge).to_be_visible()
        page.locator("#custom-challenge-metric").select_option("residents")
        page.locator("#custom-challenge-target").fill("1")
        page.locator("#custom-challenge-months").select_option("1")
        challenge.locator('[data-action="start-custom-challenge"]').press("Enter")
        active = game.save()
        assert active["customChallenge"]["metric"] == "residents"
        assert active["customChallenge"]["target"] == 1
        assert active["customChallenge"]["months"] == 1
        assert active["customChallenge"]["startedAt"] == before["clock"]["tick"]
        assert {k: v for k, v in active.items() if k != "customChallenge"} == before
        expect(challenge).to_contain_text("Open")
        expect(challenge.locator('[data-action="start-custom-challenge"]')).to_be_disabled()
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == before
        page.get_by_test_id("redo").press("Enter")
        assert game.save() == active
        game.load(active)
        assert game.save() == active
        review = (active["clock"]["tick"] // 50 + 1) * 50 + 16
        game.step(review - active["clock"]["tick"] - 1)
        assert "wonAt" not in game.save()["customChallenge"]
        expect(challenge).to_contain_text("Open")
        game.step(1)
        won = game.save()
        assert won["customChallenge"]["wonAt"] == review
        if not challenge.is_visible():
            page.get_by_test_id("tab-city").click()
        expect(challenge).to_contain_text("Won")
        game.load(won)
        assert game.save() == won
        if not challenge.is_visible():
            page.get_by_test_id("tab-city").click()
        challenge.locator('[data-action="clear-custom-challenge"]').press("Enter")
        cleared = game.save()
        assert "customChallenge" not in cleared
        assert cleared == {k: v for k, v in won.items() if k != "customChallenge"}
        page.get_by_test_id("undo").press("Enter")
        assert game.save() == won
    print(f"MOD03_CUSTOM_CHALLENGE_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
