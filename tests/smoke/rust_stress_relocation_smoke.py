"""SOC-04: player control, actual measured status and exact policy continuation."""
from playwright.sync_api import expect
from rust_game import open_game


def check(width, height):
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        tab = page.get_by_test_id("tab-housing")
        tab.click()
        policy = page.get_by_test_id("stress-relocation")
        panel = page.get_by_test_id("stress-panel")
        expect(policy).to_have_value("none")
        before = game.save()
        assert "stressRelocation" not in before.get("leaving", {})
        policy.select_option("priority")
        expect(panel).to_contain_text("Priority moves")
        expect(panel).to_contain_text("currently qualifying buildings")
        after = game.save()
        assert after["leaving"]["stressRelocation"] is True
        assert after["treasury"] == before["treasury"]
        page.get_by_test_id("undo").click()
        assert game.save() == before
        page.get_by_test_id("redo").click()
        assert game.save() == after
        game.step(50)
        future = game.save()
        game.load(after)
        if not policy.is_visible():
            tab.click()
        expect(policy).to_have_value("priority")
        expect(panel).to_contain_text("Priority moves")
        game.step(50)
        assert game.save() == future
        policy.select_option("none")
        assert "stressRelocation" not in game.save().get("leaving", {})
        print(f"STRESS_RELOCATION_PASS {width}x{height}: optional setting, measured status, undo/redo and exact 50-tick continuation", flush=True)


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
