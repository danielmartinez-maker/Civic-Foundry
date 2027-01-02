"""A real directional through restriction changes the mutual gateway shed without moving residents."""
from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height) as game:
        page = game.page
        page.emulate_media(reduced_motion="reduce")
        game.open_plain(40, 24, seed=6060, funds=2_000_000)
        game.use("road-collector", (0, 12), (39, 12))
        game.use("zone-residential", (4, 11), (14, 11))
        for tool, places in {"power": (20, 24), "water": (28, 32)}.items():
            for x in places:
                game.use(tool, (x, 13))
        game.call("setSpeed", 0)
        for _ in range(120):
            saved = game.save()
            occupied = {b["id"] for b in saved["buildings"]["items"] if b["status"] == "occupied"}
            homes = [h for h in saved["residents"]["households"] if h.get("buildingId") in occupied and h["people"]]
            if homes:
                break
            game.step(25)
        else:
            raise AssertionError("No real housed residents on the corridor")
        # Actual saved geometry must be precisely a single corridor, not an assumption
        # that a street diagram or generated layout lacks an alternative route.
        assert {(r["x"], r["y"]) for r in saved["roads"]["cells"]} == {(x, 12) for x in range(40)}
        people = sum(len(h["people"]) for h in homes)
        assert people > 0
        audit = page.locator('[data-action="road-access-audit"]')

        def sample(gateway):
            if not audit.is_visible():
                page.get_by_test_id("tab-city").click()
            audit.click()
            before = game.save()
            page.get_by_role("button", name=f"Sample gateway ({gateway}, 12)").press("Enter")
            result = page.locator("[data-commuting-shed-result]")
            expect(result).to_contain_text("not observed commutes")
            expect(result.locator("[data-commuting-heading]")).to_be_focused()
            bands = [float(value.replace(",", "")) for value in result.locator("tbody tr td:first-of-type").all_text_contents()]
            assert len(bands) == 4 and sum(bands) == people
            assert game.save() == before
            return bands

        connected, opposite = sample(0), sample(39)
        assert connected[0] > 0 and connected[3] == opposite[3] == 0
        before = game.save()
        game.call("inspect", 1, 12)
        section = page.get_by_test_id("private-car-through-turn-controls")
        ban = section.get_by_role("checkbox", name="Ban through from west to east")
        reverse = section.get_by_role("checkbox", name="Ban through from east to west")
        expect(ban).not_to_be_checked()
        ban.press("Space")
        expect(ban).to_be_checked()
        expect(reverse).not_to_be_checked()
        changed = game.save()
        assert changed["privateCarThroughTurnBans"] == [ban.get_attribute("data-through-turn-id")]
        assert changed["roads"] == before["roads"] and changed["residents"] == before["residents"]
        assert changed["traffic"] == before["traffic"]
        isolated = sample(0)
        assert isolated == [0, 0, 0, people]
        assert sample(39) == opposite
        game.load(changed)
        assert game.save() == changed and sample(0) == isolated
        game.call("inspect", 1, 12)
        expect(ban).to_be_checked()
        ban.press("Space")
        restored = game.save()
        assert "privateCarThroughTurnBans" not in restored
        assert restored["roads"] == before["roads"] and restored["residents"] == before["residents"]
        assert sample(0) == connected and sample(39) == opposite
    print(f"REG_TRN_SHED_CROSS_PASS {width}x{height}: {people} conserved residents, real single-corridor restriction and restoration")


if __name__ == "__main__":
    check(1600, 1000)
    check(1024, 650)
