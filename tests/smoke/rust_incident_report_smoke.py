"""TRN-06: read-only network report follows actual work starts, clearance and expiry."""
from playwright.sync_api import expect

from rust_game import open_game


def check(width, height):
    with open_game(width, height) as game:
        page = game.page
        game.open_plain(24, 16, seed=42, funds=250_000)
        game.use("road-local", (3, 5), (7, 5))
        game.use("road-local", (3, 5), (3, 9))
        game.use("road-local", (3, 9), (7, 9))
        game.use("road-local", (7, 5), (7, 9))
        game.call("inspect", 3, 5)
        desk = page.get_by_test_id("network-incident-report")
        counts = page.get_by_test_id("incident-report-counts")
        links = page.get_by_test_id("incident-report-links")
        end = page.get_by_test_id("incident-report-end")
        ranked = page.get_by_test_id("incident-report-link")
        works = page.get_by_test_id("road-work-zones")

        def refresh():
            before = game.save()
            summary = desk.locator("summary")
            if desk.get_attribute("open") is not None:
                summary.click()
            summary.press("Enter")
            expect(counts).to_be_visible()
            assert game.save() == before

        refresh()
        expect(counts).to_contain_text("Active records: 0")
        expect(links).to_contain_text("Affected live links: 0")
        desk.locator("summary").click()
        before = game.save()
        works.locator("select").select_option("30")
        works.get_by_role("button", name="Start work toward (4, 5)", exact=True).click()
        works.locator("select").select_option("10")
        works.get_by_role("button", name="Start complete closure toward (3, 6)", exact=True).click()
        work_save = game.save()
        assert work_save["treasury"] == before["treasury"]
        assert work_save["traffic"] == before["traffic"]
        assert work_save["clock"] == before["clock"]
        refresh()
        expect(counts).to_contain_text("Active records: 2")
        expect(counts).to_contain_text("closures: 2")
        expect(links).to_contain_text("Affected live links: 2")
        expect(links).to_contain_text("Capacity-closed directions: 2")
        expect(links).to_contain_text("lane-only blocked directions: 0")
        expect(end).to_contain_text(f"Next scheduled end: {work_save['clock']['tick'] + 10}")
        expect(ranked).to_have_count(2)
        expect(ranked.first).to_contain_text("capacity closed")
        expect(ranked.nth(1)).to_contain_text("60.0% open capacity")
        expect(ranked.nth(1)).to_contain_text("8.0 added ticks")
        observed = desk.inner_text()
        game.load(work_save)
        game.call("inspect", 3, 5)
        refresh()
        assert desk.inner_text() == observed
        desk.locator("summary").click()
        works.get_by_role("button", name="Clear work toward (3, 6)", exact=True).click()
        refresh()
        expect(counts).to_contain_text("Active records: 1")
        expect(links).to_contain_text("Capacity-closed directions: 0")
        game.step(30)
        game.call("inspect", 3, 5)
        refresh()
        expect(counts).to_contain_text("Active records: 0")
        expect(links).to_contain_text("Affected live links: 0")
        expect(ranked).to_have_count(0)
        expect(end).to_contain_text("Next scheduled end: none")
    print(f"TRN06_INCIDENT_REPORT_PASS {width}x{height}")


if __name__ == "__main__":
    for viewport in [(1600, 1000), (1024, 650)]:
        check(*viewport)
