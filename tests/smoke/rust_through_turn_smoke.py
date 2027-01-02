"""TRN-02-TURNS: actual Inspector edit, active traffic, history and topology."""
from playwright.sync_api import expect, Error

from rust_game import open_game


def check(width, height):
    with open_game(width, height) as game:
        page = game.page
        game.open_plain(24, 16, seed=42, funds=250_000)
        game.use("road-local", (3, 5), (7, 5))
        game.use("road-local", (5, 3), (5, 7))
        game.call("inspect", 5, 5)
        section = page.get_by_test_id("private-car-through-turn-controls")
        ban = section.get_by_role("checkbox", name="Ban through from west to east")
        reverse = section.get_by_role("checkbox", name="Ban through from east to west")
        before = game.save()
        assert "privateCarThroughTurnBans" not in before
        ban.press("Space")
        expect(ban).to_be_checked()
        expect(ban).to_be_focused()
        expect(reverse).not_to_be_checked()
        changed = game.save()
        name = ban.get_attribute("data-through-turn-id")
        assert changed["privateCarThroughTurnBans"] == [name]
        assert changed["privateCarLeftTurnBans"] == before["privateCarLeftTurnBans"]
        assert changed["treasury"] == before["treasury"]
        page.get_by_test_id("undo").click()
        assert game.save() == before
        page.get_by_test_id("redo").click()
        assert game.save() == changed
        game.load(changed)
        game.call("inspect", 5, 5)
        expect(ban).to_be_checked()
        expect(reverse).not_to_be_checked()
        assert game.save() == changed
        invalid = dict(changed, privateCarThroughTurnBans=[name, name])
        try:
            game.load(invalid)
        except Error:
            pass
        else:
            raise AssertionError("Duplicate through movement was accepted")
        assert game.save() == changed
        game.call("inspect", 5, 5)
        ban.press("Space")
        assert "privateCarThroughTurnBans" not in game.save()
        ban.press("Space")
        game.use("bulldoze", (6, 5))
        assert "privateCarThroughTurnBans" not in game.save()
        game.use("road-local", (6, 5))
        game.call("inspect", 5, 5)
        expect(ban).not_to_be_checked()

    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        for _ in range(120):
            save = game.save()
            found = None
            for car in save["traffic"]["vehicles"]:
                path = car["edgeIds"]
                for first, second in zip(path[car["currentEdgeIndex"]:], path[car["currentEdgeIndex"] + 1:]):
                    a, b = [tuple(map(int, p.split(","))) for p in first.removeprefix("e:n:").split(">n:")]
                    c, d = [tuple(map(int, p.split(","))) for p in second.removeprefix("e:n:").split(">n:")]
                    if b == c and (b[0] - a[0], b[1] - a[1]) == (d[0] - b[0], d[1] - b[1]):
                        found = a, b, d
                        break
                if found:
                    break
            if found:
                break
            game.call("step", 5)
        else:
            raise AssertionError("No active private car with a planned through movement")
        a, b, d = found
        directions = {(-1, 0): "west", (1, 0): "east", (0, -1): "north", (0, 1): "south"}
        origin = directions[(a[0] - b[0], a[1] - b[1])]
        destination = directions[(d[0] - b[0], d[1] - b[1])]
        game.call("inspect", *b)
        ban = page.get_by_test_id("private-car-through-turn-controls").get_by_role(
            "checkbox", name=f"Ban through from {origin} to {destination}"
        )
        before = game.save()
        ban.press("Space")
        after = game.save()
        assert after["traffic"] == before["traffic"], "active plans cannot be rewritten"
        assert after["privateCarThroughTurnBans"]
        game.step(20)
        future = game.save()
        game.load(after)
        game.step(20)
        assert game.save() == future
    print(f"TRN02_THROUGH_TURN_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
