"""Sample real local access from a selected gateway without inventing commuters."""

from playwright.sync_api import expect

from rust_game import open_game


def check(width: int, height: int) -> None:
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
        # Utility buildings may already be "occupied" even before anybody
        # lives in the city. Wait for a real housed household with people.
        for _ in range(120):
            saved = game.save()
            occupied = {it["id"] for it in saved["buildings"]["items"] if it["status"] == "occupied"}
            homes = [it for it in saved["residents"]["households"]
                     if it.get("buildingId") in occupied and it["people"]]
            if homes:
                break
            game.step(25)
        else:
            raise AssertionError("No actual occupied household with real residents by 3000 ticks")
        print(f"Housed at tick {game.state()['tick']}: {len(homes)} households, {sum(len(it['people']) for it in homes)} real people", flush=True)
        page.get_by_test_id("tab-city").click()

        def sample(x: int) -> list[float]:
            page.locator('[data-action="road-access-audit"]').click()
            prior = game.save()
            page.get_by_role("button", name=f"Sample gateway ({x}, 12)").press("Enter")
            result = page.locator("[data-commuting-shed-result]")
            expect(result).to_contain_text("not observed commutes")
            expect(result.locator("[data-commuting-heading]")).to_be_focused()
            residents = [
                float(value.replace(",", ""))
                for value in result.locator("tbody tr td:first-of-type").all_text_contents()
            ]
            assert len(residents) == 4
            assert game.save() == prior
            return residents

        connected = sample(0)
        print(f"Connected gateway bands: {connected}", flush=True)
        assert connected[0] > 0
        assert connected[3] == 0
        assert sum(connected) == sum(len(it["people"]) for it in homes)
        saved = game.save()
        game.load(saved)
        if not page.locator('[data-action="road-access-audit"]').is_visible():
            page.get_by_test_id("tab-city").click()
        assert sample(0) == connected
        assert game.save() == saved
        game.use("bulldoze", (1, 12))
        disconnected = sample(0)
        print(f"Disconnected gateway bands: {disconnected}", flush=True)
        assert disconnected[:3] == [0, 0, 0]
        assert disconnected[3] == sum(connected)
        opposite = sample(39)
        print(f"Opposite gateway bands: {opposite}", flush=True)
        assert opposite[0] == sum(connected)
        assert opposite[3] == 0
    print(f"REG01_GATEWAY_SHED_PASS {width}x{height}")


if __name__ == "__main__":
    for size in [(1600, 1000), (1024, 650)]:
        check(*size)
