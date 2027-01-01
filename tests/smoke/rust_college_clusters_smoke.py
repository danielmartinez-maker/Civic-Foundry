"""IDN-01: a funded college works with the nearby promoted trade, then stops on repeal."""

from playwright.sync_api import expect

from rust_game import open_game


def run(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        game.call("setSpeed", 0)
        game.use("college", (50, 40))
        game.call("inspect", 50, 40)
        page = game.page
        research = page.get_by_test_id("research-effort")
        expect(research).to_be_visible()
        research.select_option("Leading")
        page.get_by_test_id("research-fund").click()
        game.step(300)
        save = game.save()
        assert save["research"]["effort"] == "leading"
        assert save["research"]["knowledge"] > 0
        economy = page.get_by_test_id("tab-economy")
        economy.click()
        promote = page.get_by_test_id("promoted-trade")
        status = page.get_by_test_id("promoted-status")
        # Which businesses are open is a result of the simulation, not hard-coded.
        readings = []
        for choice in range(7):
            promote.select_option(str(choice))
            report = status.inner_text()
            readings.append(report)
            if "College partnership active:" in report:
                break
        else:
            raise AssertionError(f"No active college partnership reported: {readings}")
        assert "staffed firms" in report and "local jobs" in report, report
        checkpoint = game.save()
        assert checkpoint["saveFormat"] == 2
        game.load(checkpoint)
        if not promote.is_visible():
            economy.click()
        expect(promote).to_have_value(str(choice))
        expect(status).to_have_text(report)
        game.step(50)
        continued = game.save()
        game.load(checkpoint)
        game.step(50)
        assert game.save() == continued
        if not promote.is_visible():
            economy.click()
        promote.select_option("none")
        expect(status).to_contain_text("promotes no trade")
        assert "College partnership active:" not in status.inner_text()
        print(f"IDN01_COLLEGE_CLUSTERS_PASS {width}x{height}: {report}")


if __name__ == "__main__":
    for dimensions in ((1600, 1000), (1024, 650)):
        run(*dimensions)
