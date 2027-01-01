"""Family doctor referral settings, undo, and save continuation through the UI."""
import re

from playwright.sync_api import expect

from rust_game import open_game


def main() -> None:
    for width, height in ((1600, 1000), (1024, 650)):
        with open_game(width, height, start="play-living") as game:
            page = game.page
            game.call("setSpeed", 0)
            page.get_by_test_id("tab-city").click()
            referrals = page.get_by_test_id("specialist-referrals")
            status = page.get_by_test_id("referrals-status")
            expect(referrals).to_have_value("none")
            expect(status).to_contain_text("ordinary clinic and hospital queues")
            assert "familyDoctors" not in game.save()
            referrals.select_option("offered")
            expect(status).to_contain_text("nobody has a family doctor yet")
            expect(page.get_by_test_id("undo")).to_have_attribute(
                "aria-label", re.compile("Specialist referrals"),
            )
            page.get_by_test_id("undo").click()
            expect(referrals).to_have_value("none")
            assert "familyDoctors" not in game.save()
            page.get_by_test_id("redo").click()
            expect(referrals).to_have_value("offered")
            assert game.save()["familyDoctors"]["specialistReferrals"] is True
            if not referrals.is_visible():
                page.get_by_test_id("tab-city").click()
            page.get_by_test_id("family-doctors").select_option("paid")
            game.step(100)
            expect(status).to_contain_text("staffed hospital bed")
            expect(status).to_contain_text("ordinary queues")
            before = game.save()
            assert 0 < before["familyDoctors"]["share"] <= 0.9
            game.step(50)
            after = game.save()
            game.load(before)
            expect(referrals).to_have_value("offered")
            game.step(50)
            assert game.save() == after
            if not referrals.is_visible():
                page.get_by_test_id("tab-city").click()
            referrals.select_option("none")
            assert "specialistReferrals" not in game.save()["familyDoctors"]
            expect(status).to_contain_text("Off.")
            print("SPECIALIST_REFERRALS_PASS", width, height)


if __name__ == "__main__":
    main()
