"""Cross-check UX-03 ruler and IDN-05 real freight snapshot through Action history."""
from collections import Counter
import re

from playwright.sync_api import expect

from rust_game import open_game


def check(width: int, height: int) -> None:
    with open_game(width, height, start="play-living") as game:
        page = game.page
        game.call("setSpeed", 0)
        # Use the live economy and actual shipment ledger, not a synthetic report.
        for _ in range(100):
            game.step(5)
            saved = game.save()
            vehicles = saved["economyDomain"]["freightVehicles"]["vehicles"]
            if vehicles:
                break
        else:
            raise AssertionError("Real freight did not appear")
        game.load(saved)
        assert game.save() == saved
        grid = saved["world"]["terrain"]
        spacing = grid["metersPerCell"]
        assert spacing > 0 and grid["width"] > 5 and grid["height"] > 7

        ruler = page.get_by_test_id("planning-ruler")
        summary = ruler.locator("summary")
        undo = page.get_by_test_id("undo")
        redo = page.get_by_test_id("redo")
        history = page.get_by_role("button", name="Action history", exact=True)
        dialog = page.get_by_role("dialog", name="Action history")
        economy = page.get_by_test_id("tab-economy")
        network = page.get_by_test_id("business-network-result")
        sample = page.get_by_test_id("sample-business-network")
        placeholder = "No snapshot sampled yet."

        expect(undo).to_be_disabled()
        expect(redo).to_be_disabled()

        def ruler_holds() -> None:
            expect(ruler).to_have_attribute("open", "")
            expect(ruler).to_contain_text("Start cell (2, 3)")
            expect(ruler).to_contain_text("Target cell (5, 7)")
            expect(ruler).to_contain_text(f"Straight-line distance: {5 * spacing:.1f} m")
            expect(ruler).to_contain_text(f"Column span: {3 * spacing:.1f} m")
            expect(ruler).to_contain_text(f"Row span: {4 * spacing:.1f} m")
            expect(ruler).to_contain_text("Footprint: 4 × 5 cells")
            expect(ruler).to_contain_text(f"Footprint area: {20 * spacing * spacing:.1f} m²")

        def show_economy() -> None:
            if not sample.is_visible():
                economy.click()
            expect(sample).to_be_visible()

        def sample_network() -> str:
            show_economy()
            current = game.save()
            sample.focus()
            page.keyboard.press("Enter")
            expect(network).to_contain_text(f"Snapshot at tick {current['clock']['tick']}")
            counts = Counter(v["shipment"]["commodity"] for v in
                             current["economyDomain"]["freightVehicles"]["vehicles"])
            assert counts, "snapshot must include real freight"
            for commodity, trucks in counts.items():
                expect(network.locator(f'[data-network-good="{commodity}"]')).to_have_attribute(
                    "data-trucks", str(trucks)
                )
            assert game.save() == current, "the sample must not edit the city"
            return network.inner_text()

        game.call("inspect", 2, 3)
        expect(summary).to_be_visible()
        summary.focus()
        page.keyboard.press("Enter")
        start = ruler.get_by_role("button", name="Set ruler start at selected cell")
        start.focus()
        page.keyboard.press("Space")
        expect(start).to_be_focused()
        game.call("inspect", 5, 7)
        ruler_holds()
        assert game.save() == saved
        expect(undo).to_be_disabled()

        show_economy()
        expect(network).to_have_text(placeholder)
        snapshot = sample_network()
        ruler_holds()
        assert game.save() == saved
        expect(undo).to_be_disabled()

        # A legal, genuine policy change creates one undo step at the same tick.
        page.get_by_test_id("tab-budget").click()
        tax = page.locator('[data-tax="residential"]')
        usual = tax.input_value()
        new_rate = "20" if float(usual) == 15.0 else "15"
        tax.fill(new_rate)
        tax.press("Tab")
        expect(undo).to_have_attribute("aria-label", re.compile("^Undo Tax on homes"))
        edited = game.save()
        assert edited != saved and edited["clock"]["tick"] == saved["clock"]["tick"]
        expect(tax).to_have_value(new_rate)
        ruler_holds()

        # Cancelling the chooser must leave both read-only surfaces and city intact.
        show_economy()
        expect(network).to_have_text(snapshot, use_inner_text=True)
        history.click()
        expect(dialog).to_be_visible()
        dialog.get_by_role("button", name="Close", exact=True).click()
        expect(dialog).to_be_hidden()
        expect(history).to_be_focused()
        assert game.save() == edited
        expect(network).to_have_text(snapshot, use_inner_text=True)
        ruler_holds()

        # Actually restore a prior city: the transient report is now stale,
        # but the ruler origin is session state for the same spatial grid.
        history.click()
        dialog.get_by_role("button", name="Undo through Tax on homes").click()
        expect(dialog).to_be_hidden()
        expect(history).to_be_focused()
        assert game.save() == saved, "undo did not restore the exact city"
        expect(undo).to_be_disabled()
        expect(redo).to_be_enabled()
        show_economy()
        expect(network).to_have_text(placeholder)
        ruler_holds()
        assert sample_network() == snapshot, "same city must yield the same freight snapshot"
        assert game.save() == saved
        expect(undo).to_be_disabled()

        # Loading a city clears both session-only presentations and the undo stack.
        game.load(saved)
        assert game.save() == saved
        show_economy()
        expect(network).to_have_text(placeholder)
        expect(undo).to_be_disabled()
        expect(redo).to_be_disabled()
        game.call("inspect", 5, 7)
        expect(summary).to_be_visible()
        expect(ruler).not_to_have_attribute("open", "")
        summary.click()
        expect(ruler).to_contain_text("Set a start cell")
        expect(ruler.get_by_role("button", name="Clear ruler")).to_have_count(0)
        assert game.save() == saved
        print(f"UX03_IDN05_HISTORY_PASS {width}x{height}: {len(vehicles)} actual freight trucks, "
              "ruler preserved through undo and both views reset by reload", flush=True)


if __name__ == "__main__":
    for size in ((1600, 1000), (1024, 650)):
        check(*size)
